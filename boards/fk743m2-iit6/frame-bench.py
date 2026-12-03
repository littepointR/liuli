"""Read a board-paced --replay-trace image through J-Link and verify its LTDC scanout."""
import argparse
import csv
import math
import statistics
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import parse_qs

from jlink import Commander, FRONTS, compare_pixels, expand_snapshot
from probe import attach, issue, new_link, read_snapshot, wait_for_ack


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jlink", required=True)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--trace", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True, help="RGB565 scanout for this trace or prefix")
    parser.add_argument("--count", type=int, help="stop at this input, inclusive")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--speed", type=int, default=12000)
    parser.add_argument("--stack-watermark", action="store_true", help="measure DTCM stack use in a stack-painted diagnostics build")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--repair-check", action="store_true", help="verify disjoint back-buffer repairs across two swaps")
    mode.add_argument("--batch", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--capture-budget-ms", type=int, help="maximum allowed IRQ injection lateness in batch mode")
    parser.add_argument("--move-p95-budget-ms", type=int, help="maximum P95 from scheduled move to commit in batch mode")
    parser.add_argument("--require-upload", choices=("cpu","dma"), help="verify the selected upload path ran on each replay")
    args = parser.parse_args()
    for budget in (args.capture_budget_ms, args.move_p95_budget_ms):
        if budget is not None and (budget < 0 or not args.batch):
            parser.error("timing budgets require --batch and a nonnegative value")
    move_latencies = []
    lines = [
        line.strip()
        for line in args.trace.read_text(encoding="ascii").splitlines()[1:]
        if line.strip() and not line.lstrip().startswith("#")
    ]
    count = args.count if args.count is not None else len(lines)
    if not 1 <= count <= len(lines) or args.runs < 1:
        parser.error("invalid prefix length or run count")
    if args.move_p95_budget_ms is not None and not any(
        parse_qs(line.split(" ", 1)[1]).get("kind") == ["move"] for line in lines[:count]
    ):
        parser.error("a move P95 budget requires at least one move in the prefix")
    expected = bytearray(args.reference.read_bytes())
    if args.repair_check:
        for x,y,w,h,color in [(8,8,16,16,0x1234),(770,452,16,16,0xabcd),(400,32,1,1,0x4321)]:
            for row in range(y,y+h):
                offset = (row*800+x)*2
                expected[offset:offset+2*w] = color.to_bytes(2, "little") * w
    if len(expected) != 800 * 480 * 2:
        parser.error("expected a full 800x480 RGB565 reference")
    with TemporaryDirectory() as tmp, args.out.open("w", newline="") as output:
        commander = Commander(args.jlink, args.speed, Path(tmp))
        uid = commander.identify(args.serial)
        link = new_link(commander)
        writer = csv.writer(output)
        writer.writerow("run kind scheduled_ms dispatch_ms committed_ms frame present_us flat_us text_us path_us composite_us gradient_us shadow_us dma_wait_us cache_us write_us swap_us repair_pixels captured_ms cpu_uploads dma_uploads layer_payload_bytes layer_occupied_bytes layer_peak_bytes layer_metadata_bytes".split())
        try:
            attach(commander, link, uid)
            for run in range(1, args.runs + 1):
                link.reset(halt=True)
                link.memory_write32(0x24000000, [0] * 16)
                link.restart()
                wait_for_ack(link, 0)
                link.memory_write32(0x5000103c, [6])
                # Sequential mode may commit every input even when many are already due.
                timeout = 8 + int(lines[count-1].split()[0])/1000 + count/2
                state = issue(link, 1, 2 if args.repair_check else int(args.batch), count, timeout=timeout)
                flags = link.memory_read32(0x50001038, 1)[0]
                if (state[9] | flags) & 6 or state[3] not in FRONTS or link.memory_read32(0x500010ac, 1) != [state[3]]:
                    raise RuntimeError(f"invalid LTDC scanout {state}")
                if not 0 < state[14] <= 512 * 1024:
                    raise RuntimeError("invalid snapshot length")
                if args.repair_check and state[7] != 512:
                    raise RuntimeError(f"expected 512 repaired pixels, got {state[7]}")
                stride = state[11] if state[11] in (17,23) else 16
                path_observed = False
                data = link.memory_read32(state[12], count * stride)
                for i, line in enumerate(lines[:count]):
                    ms, query = line.split(" ", 1)
                    row = data[stride*i:stride*(i+1)]
                    if len(row) != stride or row[0] != int(ms) or not row[0] <= row[1] <= row[2]:
                        raise RuntimeError(f"wrong image or corrupted sample at {line}: {row}")
                    if stride == 16:
                        row.append("")
                    elif not row[0] <= row[16] <= row[1]:
                        raise RuntimeError(f"capture outside the dispatch interval at {line}")
                    if args.capture_budget_ms is not None and (stride == 16 or row[16]-row[0] > args.capture_budget_ms):
                        raise RuntimeError(f"missed capture deadline at {line}")
                    kind = parse_qs(query).get("kind", ["tick"])[0]
                    if kind == "move":
                        move_latencies.append(row[2]-row[0])
                    if args.require_upload and stride == 23:
                        path_observed |= row[17 if args.require_upload == "cpu" else 18] > 0
                        if args.require_upload == "cpu" and row[18]:
                            raise RuntimeError("software uploads unexpectedly used DMA2D")
                    writer.writerow([run, kind, *row, *([""] * (23-len(row)))])
                if args.require_upload and not path_observed:
                    raise RuntimeError(f"no observed {args.require_upload} upload")
                if args.stack_watermark:
                    stack_words = 128 * 1024 // 4
                    free = 0
                    for offset in range(0, stack_words, 1024):
                        words = link.memory_read32(0x20000000 + offset * 4, 1024)
                        if len(words) != 1024:
                            raise RuntimeError("short DTCM stack read")
                        free += next((i for i, v in enumerate(words) if v != 0xcccccccc), len(words))
                        if free != offset + 1024:
                            break
                    if free in (0, stack_words):
                        raise RuntimeError("missing DTCM stack watermark or no free stack")
                    print(f"run {run}: DTCM stack high-water {(stack_words-free)*4} bytes, free {free*4} bytes")
                output.flush()
                compare_pixels(f"run {run}", expand_snapshot(read_snapshot(link, state[14])), expected)
        finally:
            link.close()
    if move_latencies:
        p95 = sorted(move_latencies)[math.ceil(len(move_latencies)*0.95)-1]
        print(f"{len(move_latencies)} moves: scheduled input to commit P50={statistics.median(move_latencies):g} ms, P95={p95} ms")
        if args.move_p95_budget_ms is not None and p95 > args.move_p95_budget_ms:
            raise RuntimeError(f"move P95 of {p95} ms exceeds budget of {args.move_p95_budget_ms} ms")


if __name__ == "__main__":
    main()
