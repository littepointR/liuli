"""Audit independent full-frame references, presentation parity and per-frame distributions."""
import csv
import gzip
import json
import math
import statistics
import subprocess
from pathlib import Path

from collect import STEPS, decoded, digest, symbols
from prepare import HERE, WORK

def read_csv(path):
    with path.open() as f:
        return [{k:(v if k=="case" else int(v)) for k,v in r.items()} for r in csv.DictReader(f)]

def write_csv(path,keys,rows):
    with path.open("w") as f:
        writer=csv.DictWriter(f,fieldnames=keys)
        writer.writeheader()
        writer.writerows(rows)

def quantiles(values):
    ordered=sorted(values)
    return dict(p50=statistics.median(ordered),p95=ordered[math.ceil(len(values)*.95)-1],worst=ordered[-1])

def summarize():
    summary=[];memory=[];checks=[];overhead=[]
    for board,width,mhz,scales in [("u545",128,160,3),("h743",800,400,3)]:
        d=HERE/"results"/board
        baseline={}
        paired={}
        for m in "abc":
            elf=WORK/f"{board}-{m}-production"
            sy=symbols(elf)
            device=(d/f"{m}-production.json")
            mem=json.loads(device.read_text()) if device.exists() else {}
            from tempfile import TemporaryDirectory
            with TemporaryDirectory() as tmp:
                image=Path(tmp)/"firmware.bin"
                subprocess.run(["arm-none-eabi-objcopy","-O","binary",str(elf),str(image)],check=True)
                binsize=image.stat().st_size
            if mem:
                assert mem["elf_sha256"]==digest(elf.read_bytes()) and binsize==mem["flash_span"]
            ram=sy["__sheap"]-0x20000000 if width==128 else sy["_ebss"]-0x24000000
            memory.append(dict(board=board,mode=m,flash_bytes=binsize,static_ram=ram,stack_bytes=mem.get("stack_peak",""),external_scanout_bytes=0 if width==128 else 2*800*480*2,elf_sha256=digest(elf.read_bytes())))
            if (d/f"{m}-counts.csv").is_file():
                t=read_csv(d/f"{m}-timing.csv")
                c=read_csv(d/f"{m}-counts.csv")
                for r in c:
                    if r['run']!=1:
                        continue
                    baseline_us=statistics.median(row['build_cycles'] for row in t if row['run']>0 and row['scale']==r['scale'] and row['frame']==r['frame'])/mhz
                    overhead.append(dict(board=board,mode=m,scale=r['scale'],frame=r['frame'],timing_median_build_us=round(baseline_us,4),audit_build_us=round(r['build_cycles']/mhz,4),observed_difference_us=round(r['build_cycles']/mhz-baseline_us,4)))
            for kind in ["timing","counts"]:
                f=d/f"{m}-{kind}.csv"
                if not f.exists():continue
                rows=read_csv(f)
                for scale in range(scales):
                    frames=gzip.decompress((d/f"{m}-{kind}-{scale}.frames.gz").read_bytes())
                    for i,step in enumerate(STEPS):
                        sub=[r for r in rows if r["scale"]==scale and r["frame"]==i]
                        capture=next(r for r in sub if r["run"]==0)
                        o=capture['image_offset'];n=capture['image_length']
                        actual=decoded(frames[o:o+n],width==128)
                        expected=(WORK/"oracle"/f"{width}-{scale}-{i}.bin").read_bytes()
                        assert actual==expected
                        checks.append(dict(board=board,mode=m,build=kind,scale=scale,frame=i,bytes=len(expected),sha256=digest(actual)))
                        for r in sub:
                            fields=("presented","pixels_sent","i2c_payload","i2c_stops","events")
                            key=(scale,i);data=tuple(r[k] for k in fields)
                            if key not in baseline:baseline[key]=data
                            assert baseline[key]==data,(board,m,kind,scale,i,baseline[key],data)
                            match=(kind,scale,i,r["run"])
                            display_work=tuple(r[k] for k in ("dma_uploads","repair_pixels","replayed","text_bytes","commands","nodes"))
                            if match not in paired:
                                paired[match]=display_work
                            assert paired[match]==display_work,(board,m,match,display_work,paired[match])
                        if kind!="timing":continue
                        steady=[r for r in sub if r['run']>0]
                        for metric in ["build_cycles","total_cycles","transport_wait_cycles","swap_cycles","stop_irq_cycles","outside_waits"]:
                            vals=[(r["total_cycles"]-r["transport_wait_cycles"]-r["swap_cycles"] if metric=="outside_waits" else r[metric])/mhz for r in steady]
                            summary.append(dict(board=board,mode=m,scale=scale,frame=i,case=step['case'],events=step['events'],metric=metric.removesuffix('_cycles')+"_us",samples=len(vals),**{k:round(v,4) for k,v in quantiles(vals).items()}))
    out=HERE/"results"
    for name,rows in [('timing-summary',summary),('production-memory',memory),('verified-frames',checks),('audit-overhead',overhead)]:
        if rows:write_csv(out/(name+'.csv'),list(rows[0]),rows)
if __name__=="__main__":summarize()
