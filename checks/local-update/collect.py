"""Replay fixed batches on a serial-selected device and restore the verified pre-test image."""
import argparse,csv,gzip,os,hashlib,json,math,pathlib,re,struct,subprocess,sys,time
from prepare import HERE,WORK

FIELDS="frame build_cycles total_cycles transport_wait_cycles swap_cycles dma_uploads repair_pixels i2c_payload i2c_stops pixels_sent replayed measured nodes text_bytes commands image_offset image_length presented events declared retained_copies paint_visits emitted subtree_visits command_copies text_slots spark_samples stop_irq_cycles peak_command_slots peak_text_bytes".split()
ST="004500263232511639353236"
JL="63728773"
STEPS=list(csv.DictReader((HERE/"trace.csv").open()))
def run(cmd,log,timeout=360):
    p=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout)
    log.write_bytes(p.stdout)
    if p.returncode: raise RuntimeError(f'{log}: {p.stdout[-1800:].decode(errors="replace")}')
    return p.stdout.decode(errors="replace")
def digest(b):return hashlib.sha256(b).hexdigest()
def symbols(elf):
    out=subprocess.check_output(["arm-none-eabi-nm","-n",str(elf)],text=True)
    return {k:int(v,16) for v,k in re.findall(r"^(\w+) [A-Za-z] (\S+)$",out,re.M)}
def read_rows(data):
    return list(struct.iter_unpack(f"<{len(FIELDS)}I",data))
def decoded(data,oled):
    if oled:return data
    return b"".join(struct.pack("<H",w&65535)*(w>>16) for (w,) in struct.iter_unpack("<I",data))
def watermark(data):
    i=next((i for i in range(0,len(data),4) if data[i:i+4]!=b'\xcc'*4),len(data))
    if i in (0,len(data)): raise ValueError("invalid stack watermark")
    return len(data)-i

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("board",choices=["u545","h743"])
    p.add_argument("--modes",default="abc")
    p.add_argument("--passes",nargs="+",choices=["timing","counts","production"],default=["timing","counts","production"])
    p.add_argument("--runs",type=int,default=30)
    p.add_argument("--backup",required=True,type=pathlib.Path)
    a=p.parse_args()
    if not a.modes or any(m not in 'abc' for m in a.modes) or a.runs<1:p.error("invalid modes/runs")
    oled=a.board=="u545"; width=128 if oled else 800; scales=3
    orig=a.backup.resolve(); original=orig.read_bytes()
    if len(original)!=(524288 if oled else 2097152):raise ValueError("wrong backup size")
    raw=pathlib.Path(os.environ.get("LIULI_REPLAY_RESULTS", HERE/"results"))/a.board;raw.mkdir(parents=True,exist_ok=True)
    tmp=WORK/(a.board+"-probe");tmp.mkdir(exist_ok=True)
    def probe(name,commands):
        if oled:
            cfg=tmp/(name+".cfg");cfg.write_text("\n".join(commands+["shutdown"])+"\n")
            return run(["openocd","-f","interface/stlink.cfg","-c",f"adapter serial {ST}","-c","transport select swd","-f","target/stm32u5x.cfg","-c","adapter speed 8000","-c","gdb port disabled","-c","tcl port disabled","-c","telnet port disabled","-c","init","-f",str(cfg)],raw/(name+".log"))
        cmd=tmp/(name+".jlink");cmd.write_text("\n".join(["connect",*commands,"exit"])+"\n")
        return run(["JLinkExe","-USB",JL,"-Device","STM32H743II","-If","SWD","-Speed","4000","-AutoConnect","0","-ExitOnError","1","-CommandFile",str(cmd)],raw/(name+".log"))
    images=[]
    for m in a.modes:
        for pas in a.passes:
            elf=WORK/f"{a.board}-{m}-{pas}"; binary=tmp/(elf.name+".bin")
            subprocess.run(["arm-none-eabi-objcopy","-O","binary",str(elf),str(binary)],check=True)
            images.append((m,pas,elf,binary))
    sector=8192 if oled else 131072
    span=math.ceil(max(f.stat().st_size for _,_,_,f in images)/sector)*sector
    restore=tmp/"restore.bin";restore.write_bytes(original[:span])
    def install(binary):
        if oled:return ["reset halt",f"flash write_image erase {binary} 0x08000000 bin",f"verify_image {binary} 0x08000000 bin","reset run"]
        return ["r","h",f"loadbin {binary},0x08000000",f"verifybin {binary},0x08000000","r","g"]
    # Verify current silicon and backup before beginning any erase/program operation.
    if oled:
        probe("identity",["halt","if {([mrw 0xe0044000] & 4095) != 0x455} {error {unexpected U545 family}}",f"verify_image {orig} 0x08000000 bin","resume"])
    else:
        log=probe("identity",["h","mem32 0x5c001000,1","mem16 0x1ff1e880,1",f"verifybin {orig},0x08000000","g"])
        assert re.search(r"5C001000 = \w{5}450",log) and "1FF1E880 = 0800" in log
    try:
        for mode,pas,elf,binary in images:
            tag=mode+"-"+pas
            sy=symbols(elf)
            low=sy["__sheap"] if oled else 0x20000000
            top=sy["_stack_start"] if oled else 0x20020000
            stats=dict(elf_sha256=digest(elf.read_bytes()),flash_span=binary.stat().st_size,
                static_ram=low-0x20000000 if oled else sy["_ebss"]-0x24000000)
            commands=install(binary)
            stack=tmp/(tag+"-stack.bin")
            if pas=="production":
                commands+=["sleep 1800","halt" if oled else "h"]
            else:
                base=sy['ABC_REPORT']
                rowaddr=next(v for k,v in sy.items() if k.endswith('4ROWS'))
                imgaddr=next(v for k,v in sy.items() if k.endswith('7CAPTURE')) if oled else 0xc0400000
                rowlen=len(FIELDS)*4*len(STEPS)
                commands+=["sleep 450"]
                if oled:
                    commands+=[f"if {{[mrw {base}] != 0x41424331}} {{error {{boot failure}}}}",f"echo [format {{OLED_I2C_ADDRESS=0x%02x}} [mrw {base+32}]]",f"if {{[mrw {base+32}] != 60 && [mrw {base+32}] != 61}} {{error {{OLED did not ACK}}}}"]
                seq=0
                for scale in range(scales if oled else 0):
                    for rep in range(1+(a.runs if pas=="timing" else 1)):
                        seq+=1; rows=tmp/f"{tag}-{scale}-{rep}.rows"; cap=tmp/f"{tag}-{scale}.img"
                        if oled:
                            commands += [f"mww {base+8} {scale}",f"mww {base+12} {int(rep==0)}",f"mww {base+4} {seq}",
                                f"set loops 0; while {{[mrw {base+36}] != {seq}}} {{sleep 10; incr loops; if {{$loops > 500 || [mrw {base}] != 0x41424331}} {{error {{frame timeout or panic}}}}}}",
                                f"dump_image {rows} {rowaddr} {rowlen}"]
                            if rep==0:commands+=[f"dump_image {cap} {imgaddr} {1024*len(STEPS)}"]
                commands+=["halt" if oled else "h"]
            commands+=([f"dump_image {stack} {low} {top-low}","resume"] if oled else [f"savebin {stack},{low:#x},{top-low:#x}","g"])
            if oled or pas=="production":
                log=probe(tag,commands)
            else:
                probe(tag+"-install",install(binary))
                python=os.environ.get("LIULI_PROBE_PYTHON",sys.executable)
                run([python,str(HERE/"h743_capture.py"),str(tmp),tag,str(a.runs if pas=="timing" else 1),str(low),str(top),str(rowlen),JL],raw/(tag+".log"))
            stats.update(stack_peak=watermark(stack.read_bytes()))
            (raw/(tag+".json")).write_text(json.dumps(stats,indent=2)+"\n")
            if pas=="production":continue
            with (raw/(tag+".csv")).open("w") as f:
                w=csv.writer(f);w.writerow(["scale","run","case",*FIELDS])
                for scale in range(scales):
                    for rep in range(1+(a.runs if pas=="timing" else 1)):
                        data=(tmp/f"{tag}-{scale}-{rep}.rows").read_bytes();rows=read_rows(data)
                        if len(rows)!=len(STEPS):raise ValueError("short rows")
                        if rep==0:cap=(tmp/f"{tag}-{scale}.img").read_bytes()
                        for i,r in enumerate(rows):
                            assert r[0]==i and r[18]==len(STEPS[i]["events"].split()) and r[2]>=r[1]
                            if rep==0:
                                off,n=r[15:17];img=decoded(cap[off:off+n],oled)
                                ref=(WORK/"oracle"/f"{width}-{scale}-{i}.bin").read_bytes()
                                if img!=ref:raise ValueError(f"pixel mismatch {tag} {scale} frame {i}: {len(img)} bytes")
                            w.writerow([scale,rep,STEPS[i]["case"],*r])
                        if rep==0:
                            # Preserve lossless device readback with each frame's offset in CSV.
                            (raw/f"{tag}-{scale}.frames.gz").write_bytes(gzip.compress(cap,mtime=0))
            print(a.board,tag,"compared",scales*len(STEPS),"frames",stats,flush=True)
    finally:
        readback=tmp/"restored-full.bin"
        verify=(["halt",f"verify_image {orig} 0x08000000 bin",f"dump_image {readback} 0x08000000 {len(original)}","resume"] if oled else ["h",f"verifybin {orig},0x08000000",f"savebin {readback},0x08000000,{len(original):#x}","g"])
        probe("restore",install(restore)+verify)
        if readback.read_bytes()!=original:
            raise ValueError("full restored flash differs from backup")
        (raw/"restore.json").write_text(json.dumps(dict(bytes=len(original),sha256=digest(original),full_readback_equal=True),indent=2)+"\n")
        print(a.board,"original flash verified",digest(original),flush=True)
if __name__=="__main__":main()
