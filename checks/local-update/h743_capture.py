"""Read each H743 replay only after a fresh board acknowledgement."""
import argparse
from pathlib import Path
import shutil
import struct
import sys
import time

from prepare import ROOT

sys.path.insert(0, str(ROOT / "boards/fk743m2-iit6"))
from jlink import Commander
from probe import attach, new_link

def read_verified(link, address, size):
    if size % 4:
        raise ValueError("unaligned debug payload")
    result = bytearray()
    for offset in range(0, size, 1024):
        words = min(1024, size - offset) // 4
        for attempt in range(4):
            a = link.memory_read32(address + offset, words)
            if len(a) == words and a == link.memory_read32(address + offset, words):
                result.extend(struct.pack(f"<{words}I", *a))
                break
        else:
            raise ValueError(f"unstable SWD read at {address + offset:#x}")
    return bytes(result)

def wait(link, seq):
    until = time.monotonic() + 12
    while time.monotonic() < until:
        s = link.memory_read32(0x24000000, 16)
        if s[0] & 0xffff0000 == 0xbad00000 or s[1] & 0xffff0000 == 0xbad00000:
            raise RuntimeError(f"firmware fault {s}")
        if s[0] == 0x41424331 and s[9] == seq:
            return s
        time.sleep(.012)
    raise TimeoutError(f"replay {seq} did not finish: {s}")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path)
    parser.add_argument("tag")
    parser.add_argument("runs",type=int)
    parser.add_argument("low",type=int)
    parser.add_argument("top",type=int)
    parser.add_argument("length",type=int)
    parser.add_argument("serial")
    args=parser.parse_args()
    commander=Commander(shutil.which("JLinkExe"),4000,args.directory)
    uid=commander.identify(args.serial)
    link=new_link(commander)
    try:
        attach(commander,link,uid)
        link.reset(halt=True)
        # .report is NOLOAD, shared with previously installed applications.
        link.memory_write32(0x24000000,[0]*16)
        link.restart()
        s=wait(link,0)
        if s[5]!=args.length: raise ValueError(f"sample ABI differs: {s}")
        seq=0
        for scale in range(3):
            for rep in range(1+args.runs):
                seq+=1
                link.memory_write32(0x24000008,[scale,int(rep==0)])
                link.memory_write32(0x24000004,[seq])
                s=wait(link,seq)
                if s[1:4]!=[seq,scale,int(rep==0)] or s[5]!=args.length or s[7]>8*1024*1024:
                    raise ValueError(f"invalid replay header: {s}")
                data=read_verified(link,s[4],s[5])
                (args.directory/f"{args.tag}-{scale}-{rep}.rows").write_bytes(data)
                if rep==0:
                    if s[7]==0:raise ValueError("empty capture")
                    img=read_verified(link,s[6],s[7])
                    (args.directory/f"{args.tag}-{scale}.img").write_bytes(img)
                    print(f"scale={scale} acknowledged={seq} snapshot={len(img)} bytes",flush=True)
            print(f"scale={scale} acknowledged={seq} runs={args.runs}",flush=True)
        stack=read_verified(link,args.low,args.top-args.low)
        (args.directory/f"{args.tag}-stack.bin").write_bytes(stack)
    finally:
        link.close()
if __name__=="__main__":main()
