"""Test a bounded paint span independently of linked label geometry on the actual renderer."""
import filecmp
import hashlib
import tarfile
from pixels import replay
from run import BUILD, RESULTS, write_csv


# Experimental A/B probe comparing unreserved vs. reserved empty-track slider patches on a temporary copy; production slider behavior is unchanged.
def reserve_indicator(dst):
    f = dst/"crates/core/src/paint.rs"
    s = f.read_text()
    a = s.index("fn paint_slider_parts(")
    b = s.index("if fill_w > 0 {", a)
    s = s[:b] + s[b:].replace("if fill_w > 0 {", "if fill_w > 0 || !part.has_painter() {", 1)
    a = s.index("    pub fn slider_patch(")
    removal = "        if fill == 0 {\n            return None;\n        }\n"
    assert removal in s[a:s.index("    pub fn apply_slider_patch", a)]
    f.write_text(s[:a]+s[a:].replace(removal, "", 1))


def main():
    rows, images = [], []
    for linked in (True, False):
        previous = None
        for reserve in (False, True):
            out = BUILD/f"frames-{int(linked)}-{int(reserve)}"
            variant = replay("fixed", prepare=reserve_indicator if reserve else None,
                             flags_extra="" if linked else "--cfg isolate_indicator",
                             capture=out)
            for r in variant:
                rows.append(dict(linked_percent=int(linked), reserve=int(reserve), **r))
            if previous is not None:
                for w,h in [(128,64),(800,480)]:
                    name = f"{w}x{h}.rgb565"
                    assert (out/name).stat().st_size == 33*w*h*2
                    assert filecmp.cmp(previous/name,out/name,shallow=False)
                    images.append(dict(linked_percent=int(linked),width=w,height=h,frames=33,
                                       rgb565_sha256=hashlib.sha256((out/name).read_bytes()).hexdigest()))
            previous = out
    isolated_edges = [r for r in rows if not r["linked_percent"] and r["events"] in ("B0","B100")]
    assert len(isolated_edges) == 8
    for row in isolated_edges:
        assert row["path"] == ("patch" if row["reserve"] else "full"), row
    write_csv("packets.csv",rows)
    write_csv("packet-pixels.csv",images)
    with tarfile.open(RESULTS/"rgb565-frames.tar.gz", "w:gz") as tar:
        for linked in (0, 1):
            for reserve in (0, 1):
                name = f"frames-{linked}-{reserve}"
                for file in sorted((BUILD/name).glob("*.rgb565")):
                    tar.add(file, arcname=f"{name}/{file.name}")


if __name__ == "__main__":
    main()
