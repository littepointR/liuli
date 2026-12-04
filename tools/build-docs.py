#!/usr/bin/env python3
"""Ergonomic static site generator & anti-rot validator for docs/manual/ -> docs/site/."""

from __future__ import annotations

import argparse
import html
import json
import os
import re
import shutil
import sys
import tomllib
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[1]
MANUAL_DIR = ROOT / "docs" / "manual"
SITE_DIR = ROOT / "docs" / "site"
ASSETS_SRC_DIR = ROOT / "docs" / "assets"
DEMOS_SRC = ROOT / "apps" / "manual-demo" / "browser.js"
SUMMARY_PATH = MANUAL_DIR / "SUMMARY.md"


def workspace_pkg_dirs(root: Path) -> dict[str, Path]:
    ws = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    out: dict[str, Path] = {}
    for rel in ws.get("workspace", {}).get("members", []):
        p = (root / rel).resolve()
        manifest = p / "Cargo.toml"
        if manifest.is_file():
            pkg = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
            if "name" in pkg:
                out[pkg["name"]] = p
    return out


class NavEntry(NamedTuple):
    section: str
    subgroup: str  # empty string if directly under ## section
    title: str
    rel_md: str  # posix path relative to docs/manual/


def gfm_slug(heading_text: str) -> str:
    clean = re.sub(r"!\[([^\]]*)\]\([^)]*\)", r"\1", heading_text)
    clean = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", clean)
    clean = clean.replace("`", "")
    clean = clean.strip().lower()
    out: list[str] = []
    for ch in clean:
        if ch.isalnum() or ch in ("_", "-"):
            out.append(ch)
        elif ch.isspace():
            out.append("-")
    return "".join(out) or "section"


class UniqueSlugs:
    def __init__(self) -> None:
        self.counts: dict[str, int] = {}

    def make(self, heading_text: str) -> str:
        base = gfm_slug(heading_text)
        n = self.counts.get(base, 0)
        self.counts[base] = n + 1
        return base if n == 0 else f"{base}-{n}"


def parse_summary(summary_path: Path) -> list[NavEntry]:
    entries: list[NavEntry] = []
    current_section = "总览"
    current_subgroup = ""
    link_re = re.compile(r"^\s*[-*]\s+\[([^\]]+)\]\(([^)]+)\)")
    h2_re = re.compile(r"^##\s+(.+?)\s*$")
    h3_re = re.compile(r"^###\s+(.+?)\s*$")
    for raw in summary_path.read_text(encoding="utf-8").splitlines():
        hm2 = h2_re.match(raw)
        if hm2:
            current_section = hm2.group(1).strip().replace("`", "")
            current_subgroup = ""
            continue
        hm3 = h3_re.match(raw)
        if hm3:
            current_subgroup = hm3.group(1).strip().replace("`", "")
            continue
        lm = link_re.match(raw)
        if lm:
            title = lm.group(1).strip().replace("`", "")
            rel = lm.group(2).strip().split("#", 1)[0]
            entries.append(NavEntry(current_section, current_subgroup, title, rel))
    return entries


RUST_KEYWORDS = {
    "pub", "fn", "struct", "enum", "trait", "impl", "for", "where", "let", "mut",
    "const", "static", "use", "mod", "crate", "super", "self", "Self", "match",
    "if", "else", "loop", "while", "return", "break", "continue", "in", "as",
    "type", "move", "ref", "unsafe", "async", "await", "dyn", "true", "false",
}
RUST_TYPES = {
    "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "usize", "isize", "f32",
    "bool", "str", "Option", "Some", "None", "Result", "Ok", "Err", "App", "Engine",
    "Storage", "Model", "Msg", "Change", "Key", "NodeProps", "Length", "EdgeInsets",
    "Align", "Justify", "Theme", "ThemePreset", "ColorMode", "ThemedUi", "Children",
    "WidgetCanvas", "StoredProps", "PaintState", "TextRef", "IconKind", "ButtonVariant",
    "UiAction", "ActionKind", "RawInput", "PointerEvent", "PointerPhase", "InstantMs",
    "NextWakeup", "BuildError", "PresentError", "PresentStatus", "TransactionError",
    "LayoutError", "DisplaySink", "DmaSink", "DmaCoordinator", "AlignedBand", "TeGate",
    "MonoFrame", "Size", "Rect", "Point", "Rgb565", "QrCode", "QrEcc", "FixedTextEditor",
    "ImeState", "WaveformBuffer", "SpinBoxState", "DatePickerState", "CalendarState",
    "TimePickerState", "DurationPickerState", "WeekdayRepeatState", "ChartAxisSpec",
    "ChartSeries", "ThresholdBand", "ChartCursor", "DonutSlice", "HBarItem", "GaugeSpec",
    "Navigator", "Tabs", "TabPage", "TabLayout", "Menu", "MenuState", "BottomSheet",
    "NavigationDrawer", "OverlayPresence", "PageTransition", "TransitionKind",
    "InputSpec", "InputProfile", "SingleButton", "SingleButtonConfig", "RotaryDetent",
}


def highlight_code(code: str, lang: str) -> str:
    lang = lang.strip().lower()
    if lang not in ("rust", "rs", "toml", "powershell", "ps1", "sh", "bash"):
        return html.escape(code)

    if lang in ("rust", "rs"):
        tokens: list[str] = []
        pat = re.compile(
            r"(//[^\n]*)"
            r'|("(?:\\.|[^"\\])*")'
            r"|\b(#[!\[][^\n\]]*\])"
            r"|\b(\d[\d_]*(?:u8|u16|u32|u64|i8|i16|i32|i64|usize|isize)?)\b"
            r"|\b([A-Za-z_][A-Za-z0-9_]*)\b"
        )
        pos = 0
        for m in pat.finditer(code):
            if m.start() > pos:
                tokens.append(html.escape(code[pos:m.start()]))
            comment, string, attr, num, ident = m.groups()
            if comment is not None:
                tokens.append(f'<span class="tok-com">{html.escape(comment)}</span>')
            elif string is not None:
                tokens.append(f'<span class="tok-str">{html.escape(string)}</span>')
            elif attr is not None:
                tokens.append(f'<span class="tok-attr">{html.escape(attr)}</span>')
            elif num is not None:
                tokens.append(f'<span class="tok-num">{html.escape(num)}</span>')
            elif ident is not None:
                if ident in RUST_KEYWORDS:
                    tokens.append(f'<span class="tok-kw">{html.escape(ident)}</span>')
                elif ident in RUST_TYPES or (ident[:1].isupper() and any(c.islower() for c in ident)):
                    tokens.append(f'<span class="tok-ty">{html.escape(ident)}</span>')
                else:
                    tokens.append(html.escape(ident))
            pos = m.end()
        if pos < len(code):
            tokens.append(html.escape(code[pos:]))
        return "".join(tokens)

    out_lines: list[str] = []
    for line in code.splitlines(keepends=True):
        stripped = line.lstrip()
        if stripped.startswith("#"):
            out_lines.append(f'<span class="tok-com">{html.escape(line)}</span>')
            continue
        line_tokens: list[str] = []
        p2 = 0
        for m in re.finditer(r'("(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|#[ \t][^\n]*|--[A-Za-z0-9_-]+)', line):
            if m.start() > p2:
                line_tokens.append(html.escape(line[p2:m.start()]))
            tok = m.group(0)
            if tok.startswith("#"):
                line_tokens.append(f'<span class="tok-com">{html.escape(tok)}</span>')
            elif tok.startswith("--"):
                line_tokens.append(f'<span class="tok-attr">{html.escape(tok)}</span>')
            else:
                line_tokens.append(f'<span class="tok-str">{html.escape(tok)}</span>')
            p2 = m.end()
        if p2 < len(line):
            line_tokens.append(html.escape(line[p2:]))
        out_lines.append("".join(line_tokens))
    return "".join(out_lines)


def rewrite_link_target(target: str, source_md: Path, copied_hw: set[str], is_image: bool) -> str:
    if re.match(r"^[a-zA-Z]+://", target) or target.startswith("#") or target.startswith("mailto:"):
        return target

    if "#" in target:
        path_part, frag = target.split("#", 1)
        frag_suffix = "#" + frag
    else:
        path_part, frag_suffix = target, ""

    if not path_part:
        return target

    resolved = (source_md.parent / path_part).resolve()
    cur_site_dir = (SITE_DIR / source_md.relative_to(MANUAL_DIR)).parent
    rel_root = os.path.relpath(SITE_DIR, cur_site_dir).replace("\\", "/")
    prefix = "" if rel_root == "." else rel_root + "/"

    try:
        rel_manual = resolved.relative_to(MANUAL_DIR)
        if resolved.suffix == ".md":
            rel_html = rel_manual.with_suffix(".html").as_posix()
            return os.path.relpath(SITE_DIR / rel_html, cur_site_dir).replace("\\", "/") + frag_suffix
    except ValueError:
        pass

    hw_dir = (ROOT / "docs" / "hardware").resolve()
    try:
        rel_hw = resolved.relative_to(hw_dir)
        if is_image or resolved.suffix.lower() in (".png", ".gif", ".jpg", ".jpeg", ".svg", ".webp"):
            copied_hw.add(rel_hw.as_posix())
            return f"{prefix}assets/hardware/{rel_hw.as_posix()}"
    except ValueError:
        pass

    assets_dir = ASSETS_SRC_DIR.resolve()
    try:
        rel_ast = resolved.relative_to(assets_dir)
        return f"{prefix}assets/{rel_ast.as_posix()}"
    except ValueError:
        pass

    return os.path.relpath(resolved, cur_site_dir).replace("\\", "/") + frag_suffix


def render_inline(text: str, source_md: Path, copied_hw: set[str]) -> str:
    placeholders: dict[str, str] = {}

    def stash(raw_html: str) -> str:
        key = f"\x00PH{len(placeholders)}\x00"
        placeholders[key] = raw_html
        return key

    def repl_code(m: re.Match[str]) -> str:
        return stash(f"<code>{html.escape(m.group(2))}</code>")

    work = re.sub(r"(`+)([^`]+?)\1", repl_code, text)

    def repl_img(m: re.Match[str]) -> str:
        alt, src = m.group(1), m.group(2).strip()
        new_src = rewrite_link_target(src, source_md, copied_hw, is_image=True)
        return stash(f'<img src="{html.escape(new_src, quote=True)}" alt="{html.escape(alt, quote=True)}" loading="lazy" />')

    work = re.sub(r"!\[([^\]]*)\]\(([^)]+)\)", repl_img, work)

    def repl_link(m: re.Match[str]) -> str:
        label, href = m.group(1), m.group(2).strip()
        new_href = rewrite_link_target(href, source_md, copied_hw, is_image=False)
        label_html = render_inline_formatting_only(html.escape(label), placeholders)
        ext_attr = ' target="_blank" rel="noopener"' if new_href.startswith("http") else ""
        return stash(f'<a href="{html.escape(new_href, quote=True)}"{ext_attr}>{label_html}</a>')

    work = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", repl_link, work)

    escaped = html.escape(work)
    return render_inline_formatting_only(escaped, placeholders)


def render_inline_formatting_only(escaped: str, placeholders: dict[str, str]) -> str:
    escaped = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", escaped)
    escaped = re.sub(r"(?<!\*)\*([^*]+?)\*(?!\*)", r"<em>\1</em>", escaped)
    escaped = re.sub(r"~~(.+?)~~", r"<del>\1</del>", escaped)
    for _ in range(3):
        if "\x00PH" not in escaped:
            break
        for k, v in placeholders.items():
            escaped = escaped.replace(k, v)
    return escaped


def split_table_row(line: str) -> list[str]:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|"):
        s = s[:-1]
    cells: list[str] = []
    cur: list[str] = []
    in_code = False
    i = 0
    while i < len(s):
        ch = s[i]
        if ch == "\\" and i + 1 < len(s) and s[i + 1] == "|":
            cur.append("|")
            i += 2
            continue
        if ch == "`":
            in_code = not in_code
        if ch == "|" and not in_code:
            cells.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
        i += 1
    cells.append("".join(cur).strip())
    return cells


ALERT_META = {
    "NOTE": ("说明 Note", "note"),
    "TIP": ("实战建议 Tip", "tip"),
    "IMPORTANT": ("设计契约 Important", "important"),
    "WARNING": ("边界注意 Warning", "warning"),
    "CAUTION": ("危险警告 Caution", "caution"),
}


class RenderedPage(NamedTuple):
    title: str
    html_body: str
    toc: list[tuple[int, str, str]]
    plain_text: str


def extract_directive_block(lines: list[str], start_idx: int) -> tuple[list[str], int]:
    """Read lines inside a :::directive ... ::: block respecting nested fences."""
    inner: list[str] = []
    i = start_idx + 1
    n = len(lines)
    depth = 1
    in_fence = False
    while i < n:
        raw = lines[i]
        s = raw.strip()
        if s.startswith("```") or s.startswith("~~~"):
            in_fence = not in_fence
            inner.append(raw)
            i += 1
            continue
        if not in_fence:
            if s.startswith(":::") and s != ":::":
                depth += 1
            elif s == ":::":
                depth -= 1
                if depth == 0:
                    return inner, i + 1
        inner.append(raw)
        i += 1
    return inner, i


def render_markdown(
    md_text: str,
    source_md: Path,
    copied_hw: set[str],
    slugger: UniqueSlugs | None = None,
) -> RenderedPage:
    lines = md_text.splitlines()
    n = len(lines)
    i = 0
    if slugger is None:
        slugger = UniqueSlugs()
    toc: list[tuple[int, str, str]] = []
    out: list[str] = []
    plain_parts: list[str] = []
    page_title = source_md.stem

    while i < n:
        line = lines[i]
        stripped = line.strip()
        if not stripped:
            i += 1
            continue

        # Single-line directive: :::playground <id>
        pm = re.match(r"^:::playground\s+([A-Za-z0-9_-]+)\s*$", stripped)
        if pm:
            pg_id = pm.group(1)
            out.append(f'<div class="pg-mount" data-playground="{html.escape(pg_id, quote=True)}"></div>')
            i += 1
            continue

        # Multi-line container directives (:::lead, :::specs, :::cards, :::tabs, :::steps, :::bento, :::details)
        dm = re.match(r"^:::(lead|specs|cards|tabs|steps|bento|details)(?:\s+(.*))?$", stripped)
        if dm:
            kind = dm.group(1)
            arg = (dm.group(2) or "").strip()
            inner, next_i = extract_directive_block(lines, i)
            i = next_i
            inner_text = "\n".join(inner).strip()

            if kind == "lead":
                sub = render_markdown(inner_text, source_md, copied_hw, slugger)
                out.append(f'<div class="doc-lead">{sub.html_body}</div>')
                plain_parts.append(sub.plain_text)

            elif kind == "specs":
                parts_list = [p.strip() for p in inner_text.replace("\n", "|").split("|") if p.strip()]
                pills_html = []
                for p in parts_list:
                    if ":" in p or "：" in p:
                        sep = "：" if "：" in p and (":" not in p or p.index("：") < p.index(":")) else ":"
                        k_lbl, v_lbl = p.split(sep, 1)
                        pills_html.append(
                            f'<div class="spec-pill"><span>{render_inline(k_lbl.strip(), source_md, copied_hw)}</span>'
                            f'<strong>{render_inline(v_lbl.strip(), source_md, copied_hw)}</strong></div>'
                        )
                    else:
                        pills_html.append(f'<div class="spec-pill"><strong>{render_inline(p, source_md, copied_hw)}</strong></div>')
                    plain_parts.append(p)
                out.append(f'<div class="specs-bar">{"".join(pills_html)}</div>')

            elif kind == "details":
                sub = render_markdown(inner_text, source_md, copied_hw, slugger)
                out.append(
                    f'<details class="doc-details"><summary>{render_inline(arg or "详情与避坑提示", source_md, copied_hw)}</summary>'
                    f'<div class="doc-details-body">{sub.html_body}</div></details>'
                )
                plain_parts.append(arg + " " + sub.plain_text)

            elif kind == "steps":
                # Split by H3 or keep blocks inside step-rail
                step_chunks: list[tuple[str, list[str]]] = []
                cur_title = ""
                cur_body: list[str] = []
                for ln in inner:
                    hm3 = re.match(r"^###\s+(.+)$", ln.strip())
                    if hm3:
                        if cur_title or cur_body:
                            step_chunks.append((cur_title, cur_body))
                        cur_title = hm3.group(1).strip()
                        cur_body = []
                    else:
                        cur_body.append(ln)
                if cur_title or cur_body:
                    step_chunks.append((cur_title, cur_body))
                steps_html = []
                for idx_s, (st_title, st_lines) in enumerate(step_chunks, 1):
                    sub = render_markdown("\n".join(st_lines), source_md, copied_hw, slugger)
                    toc.extend(sub.toc)
                    plain_parts.append(st_title + " " + sub.plain_text)
                    steps_html.append(
                        f'<div class="step-item"><div class="step-num">{idx_s}</div>'
                        f'<div class="step-content"><h3>{render_inline(st_title, source_md, copied_hw)}</h3>'
                        f'{sub.html_body}</div></div>'
                    )
                out.append(f'<div class="steps-rail">{"".join(steps_html)}</div>')

            elif kind == "tabs":
                tab_chunks: list[tuple[str, list[str]]] = []
                cur_lbl = ""
                cur_lines: list[str] = []
                in_f = False
                for ln in inner:
                    st = ln.strip()
                    if st.startswith("```") or st.startswith("~~~"):
                        in_f = not in_f
                    if not in_f and st.startswith("@tab "):
                        if cur_lbl or cur_lines:
                            tab_chunks.append((cur_lbl, cur_lines))
                        cur_lbl = st[5:].strip()
                        cur_lines = []
                    else:
                        cur_lines.append(ln)
                if cur_lbl or cur_lines:
                    tab_chunks.append((cur_lbl, cur_lines))

                btns = []
                panels = []
                for idx_t, (lbl, t_lines) in enumerate(tab_chunks):
                    sub = render_markdown("\n".join(t_lines), source_md, copied_hw, slugger)
                    plain_parts.append(lbl + " " + sub.plain_text)
                    act = " active" if idx_t == 0 else ""
                    hid = "" if idx_t == 0 else " hidden"
                    btns.append(f'<button type="button" class="tab-btn{act}" data-tidx="{idx_t}" data-tlabel="{html.escape(lbl, quote=True)}">{html.escape(lbl)}</button>')
                    panels.append(f'<div class="tab-panel{act}" data-pidx="{idx_t}"{hid}>{sub.html_body}</div>')
                out.append(f'<div class="tabs-box"><div class="tabs-bar">{"".join(btns)}</div>{"".join(panels)}</div>')

            elif kind == "cards":
                card_chunks: list[tuple[str, str, list[str]]] = []
                cur_hdr = ("", "")
                cur_lines = []
                for ln in inner:
                    st = ln.strip()
                    if st.startswith("@item "):
                        if cur_hdr[0] or cur_lines:
                            card_chunks.append((cur_hdr[0], cur_hdr[1], cur_lines))
                        meta = [x.strip() for x in st[6:].split("|", 1)]
                        cur_hdr = (meta[0], meta[1] if len(meta) > 1 else "")
                        cur_lines = []
                    else:
                        cur_lines.append(ln)
                if cur_hdr[0] or cur_lines:
                    card_chunks.append((cur_hdr[0], cur_hdr[1], cur_lines))
                cols_cls = "cards-grid cols-3" if len(card_chunks) == 3 else "cards-grid cols-2"
                cards_html = []
                for c_title, c_badge, c_lines in card_chunks:
                    sub = render_markdown("\n".join(c_lines), source_md, copied_hw, slugger)
                    plain_parts.append(c_title + " " + sub.plain_text)
                    badge_html = f'<span class="card-badge">{render_inline(c_badge, source_md, copied_hw)}</span>' if c_badge else ""
                    cards_html.append(
                        f'<div class="info-card" data-filterable><div class="info-card-hdr">'
                        f'<strong>{render_inline(c_title, source_md, copied_hw)}</strong>{badge_html}</div>'
                        f'<div class="info-card-body">{sub.html_body}</div></div>'
                    )
                out.append(f'<div class="{cols_cls}">{"".join(cards_html)}</div>')

            elif kind == "bento":
                bento_items: list[str] = []
                for ln in inner:
                    st = ln.strip()
                    if not st.startswith("@card "):
                        continue
                    parts_b = [x.strip() for x in st[6:].split("|")]
                    b_title = parts_b[0] if len(parts_b) > 0 else ""
                    b_href = parts_b[1] if len(parts_b) > 1 else "#"
                    b_tag = parts_b[2] if len(parts_b) > 2 else ""
                    b_desc = parts_b[3] if len(parts_b) > 3 else ""
                    rewritten = rewrite_link_target(b_href, source_md, copied_hw, is_image=False)
                    plain_parts.append(b_title + " " + b_desc)
                    tag_html = f'<span class="bento-tag">{html.escape(b_tag)}</span>' if b_tag else ""
                    bento_items.append(
                        f'<a class="bento-card" data-filterable href="{html.escape(rewritten, quote=True)}">'
                        f'<div class="bento-top"><strong>{render_inline(b_title, source_md, copied_hw)}</strong>{tag_html}</div>'
                        f'<p>{render_inline(b_desc, source_md, copied_hw)}</p></a>'
                    )
                out.append(f'<div class="bento-grid">{"".join(bento_items)}</div>')

            continue

        # Raw HTML (<div ...>, <svg ...>, <input ...>) pass-through
        if stripped.startswith("<div ") or stripped.startswith("<svg ") or stripped.startswith("<input "):
            if stripped.startswith("<input "):
                out.append(line)
                i += 1
                continue
            tag_name = "svg" if stripped.startswith("<svg ") else "div"
            raw_block: list[str] = []
            depth = 0
            while i < n:
                cur_line = lines[i]
                raw_block.append(cur_line)
                depth += len(re.findall(rf"<{tag_name}\b", cur_line))
                depth -= len(re.findall(rf"</{tag_name}>", cur_line))
                i += 1
                if depth <= 0:
                    break
            raw_html = "\n".join(raw_block)
            raw_html = re.sub(
                r'src="([^"]+)"',
                lambda m: f'src="{html.escape(rewrite_link_target(m.group(1), source_md, copied_hw, is_image=True), quote=True)}"',
                raw_html,
            )
            raw_html = re.sub(
                r'href="([^"]+)"',
                lambda m: f'href="{html.escape(rewrite_link_target(m.group(1), source_md, copied_hw, is_image=False), quote=True)}"',
                raw_html,
            )
            out.append(raw_html)
            continue

        # Fenced code blocks
        fm = re.match(r"^(`{3,}|~{3,})(.*)$", stripped)
        if fm:
            fence_char, fence_len = fm.group(1)[0], len(fm.group(1))
            lang = fm.group(2).strip()
            code_lines: list[str] = []
            i += 1
            while i < n:
                end_line = lines[i].strip()
                if end_line.startswith(fence_char * fence_len) and set(end_line) == {fence_char}:
                    i += 1
                    break
                code_lines.append(lines[i])
                i += 1
            code_str = "\n".join(code_lines)
            lang_label = html.escape(lang or "text")
            highlighted = highlight_code(code_str, lang)
            out.append(
                f'<div class="code-wrap"><div class="code-head"><span class="code-lang">{lang_label}</span>'
                f'<button class="copy-btn" type="button" onclick="copyCode(this)">复制</button></div>'
                f'<pre><code class="lang-{lang_label}">{highlighted}</code></pre></div>'
            )
            continue

        # Horizontal rule
        if re.match(r"^([-*_])\1{2,}\s*$", stripped):
            out.append("<hr />")
            i += 1
            continue

        # ATX Heading
        hm = re.match(r"^(#{1,6})\s+(.+?)\s*$", stripped)
        if hm:
            lvl = len(hm.group(1))
            raw_heading = hm.group(2)
            plain_heading = re.sub(r"`|\[([^\]]+)\]\([^)]*\)", lambda m: m.group(1) or "", raw_heading).strip()
            if lvl == 1 and page_title == source_md.stem:
                page_title = plain_heading
            slug = slugger.make(raw_heading)
            if lvl in (2, 3):
                toc.append((lvl, slug, plain_heading))
            inner_h = render_inline(raw_heading, source_md, copied_hw)
            out.append(
                f'<h{lvl} id="{html.escape(slug, quote=True)}">'
                f'<a class="anchor-link" href="#{html.escape(slug, quote=True)}" title="复制小节链接">#</a>{inner_h}</h{lvl}>'
            )
            plain_parts.append(plain_heading)
            i += 1
            continue

        # Blockquote / GitHub Alert
        if stripped.startswith(">"):
            bq_lines: list[str] = []
            while i < n and (lines[i].strip().startswith(">") or (lines[i].strip() != "" and bq_lines and not re.match(r"^(#{1,6}|:::|```|~~~|\||[-*]\s|\d+\.\s)", lines[i].strip()))):
                text_line = lines[i].strip()
                if text_line.startswith(">"):
                    text_line = text_line[1:].lstrip(" ")
                bq_lines.append(text_line)
                i += 1
            alert_match = re.match(r"^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$", bq_lines[0]) if bq_lines else None
            if alert_match:
                kind = alert_match.group(1)
                title_lbl, css_cls = ALERT_META[kind]
                rest = ([alert_match.group(2)] if alert_match.group(2) else []) + bq_lines[1:]
                body_html = "<br />".join(render_inline(ln, source_md, copied_hw) for ln in rest if ln)
                out.append(
                    f'<div class="callout callout-{css_cls}">'
                    f'<div class="callout-title">{html.escape(title_lbl)}</div>'
                    f'<div class="callout-body">{body_html}</div></div>'
                )
            else:
                body_html = " ".join(render_inline(ln, source_md, copied_hw) for ln in bq_lines)
                out.append(f"<blockquote><p>{body_html}</p></blockquote>")
            plain_parts.extend(bq_lines)
            continue

        # GFM Table
        if "|" in line and i + 1 < n and re.match(r"^\s*\|?(\s*:?-{2,}:?\s*\|)+\s*:?-{2,}:?\s*\|?\s*$", lines[i + 1]):
            headers = split_table_row(lines[i])
            aligns_raw = split_table_row(lines[i + 1])
            aligns: list[str] = []
            for a in aligns_raw:
                if a.startswith(":") and a.endswith(":"):
                    aligns.append(' style="text-align:center"')
                elif a.endswith(":"):
                    aligns.append(' style="text-align:right"')
                else:
                    aligns.append("")
            i += 2
            rows: list[list[str]] = []
            while i < n and "|" in lines[i] and lines[i].strip():
                rows.append(split_table_row(lines[i]))
                i += 1
            thead = "".join(
                f'<th{aligns[c] if c < len(aligns) else ""}>{render_inline(h_cell, source_md, copied_hw)}</th>'
                for c, h_cell in enumerate(headers)
            )
            tbody_rows = []
            for r in rows:
                tds = "".join(
                    f'<td{aligns[c] if c < len(aligns) else ""}>{render_inline(r[c] if c < len(r) else "", source_md, copied_hw)}</td>'
                    for c in range(len(headers))
                )
                tbody_rows.append(f'<tr data-filterable>{tds}</tr>')
                plain_parts.extend(r)
            out.append(f'<div class="table-wrap"><table><thead><tr>{thead}</tr></thead><tbody>{"".join(tbody_rows)}</tbody></table></div>')
            continue

        # Standalone Image
        if re.match(r"^!\[[^\]]*\]\([^)]+\)$", stripped):
            img_html = render_inline(stripped, source_md, copied_hw)
            alt_m = re.match(r"^!\[([^\]]*)\]", stripped)
            cap = f"<figcaption>{html.escape(alt_m.group(1))}</figcaption>" if alt_m and alt_m.group(1) else ""
            out.append(f'<figure class="doc-figure">{img_html}{cap}</figure>')
            i += 1
            continue

        # Unordered / Ordered / Task List
        if re.match(r"^[-*]\s+", stripped) or re.match(r"^\d+\.\s+", stripped):
            is_ordered = bool(re.match(r"^\d+\.\s+", stripped))
            tag = "ol" if is_ordered else "ul"
            items_html: list[str] = []
            has_tasks = False
            while i < n:
                cur = lines[i]
                cur_s = cur.strip()
                if not cur_s:
                    break
                indent = len(cur) - len(cur.lstrip(" "))
                item_m = re.match(r"^(?:[-*]|\d+\.)\s+(.*)$", cur_s)
                if item_m:
                    item_txt = item_m.group(1)
                    chk_m = re.match(r"^\[( |x|X)\]\s+(.*)$", item_txt)
                    if chk_m:
                        has_tasks = True
                        checked = "checked " if chk_m.group(1).lower() == "x" else ""
                        content = (
                            f'<label class="task-item">'
                            f'<input type="checkbox" class="interactive-chk" {checked}/> '
                            f'<span>{render_inline(chk_m.group(2), source_md, copied_hw)}</span></label>'
                        )
                    else:
                        content = render_inline(item_txt, source_md, copied_hw)
                    plain_parts.append(item_txt)
                    if indent >= 2 and items_html:
                        prev = items_html.pop()
                        items_html.append(prev[:-5] + f'<div class="sub-item">{content}</div></li>')
                    else:
                        items_html.append(f"<li>{content}</li>")
                    i += 1
                elif indent >= 2 and items_html:
                    prev = items_html.pop()
                    items_html.append(prev[:-5] + f" {render_inline(cur_s, source_md, copied_hw)}</li>")
                    i += 1
                else:
                    break
            cls_attr = ' class="signoff-list" data-signoff-list="true"' if has_tasks else ""
            out.append(f"<{tag}{cls_attr}>{''.join(items_html)}</{tag}>")
            continue

        # Standard Paragraph
        para_lines: list[str] = []
        while i < n:
            cur_s = lines[i].strip()
            if (
                not cur_s
                or cur_s.startswith("#")
                or cur_s.startswith(">")
                or cur_s.startswith(":::")
                or cur_s.startswith("```")
                or cur_s.startswith("~~~")
                or cur_s.startswith("<div ")
                or cur_s.startswith("<svg ")
                or cur_s.startswith("<input ")
                or re.match(r"^([-*_])\1{2,}\s*$", cur_s)
                or re.match(r"^(?:[-*]|\d+\.)\s+", cur_s)
                or ("|" in lines[i] and i + 1 < n and re.match(r"^\s*\|?(\s*:?-{2,}:?\s*\|)+\s*:?-{2,}:?\s*\|?\s*$", lines[i + 1]))
            ):
                break
            para_lines.append(cur_s)
            i += 1
        joined = " ".join(para_lines)
        plain_parts.append(joined)
        out.append(f"<p>{render_inline(joined, source_md, copied_hw)}</p>")

    plain_clean = re.sub(r"[`*_\[\]#|]", " ", " ".join(plain_parts))
    plain_clean = re.sub(r"\s+", " ", plain_clean).strip()
    return RenderedPage(page_title, "\n".join(out), toc, plain_clean)


STYLE_CSS = r"""
:root {
  --bg: #080f0e;
  --bg-elev: rgba(16, 26, 24, 0.88);
  --bg-solid: #0f1a18;
  --bg-soft: rgba(24, 39, 36, 0.78);
  --bg-code: #0b1412;
  --text: #eaf1ee;
  --text-muted: #8ea59d;
  --border: rgba(126, 200, 182, 0.16);
  --border-strong: rgba(126, 200, 182, 0.30);
  --accent: #f3b66f;
  --accent-ink: #101916;
  --celadon: #6bc4b0;
  --celadon-soft: rgba(107, 196, 176, 0.15);
  --amber-soft: rgba(243, 182, 111, 0.15);
  --glass-shadow: 0 18px 44px rgba(0, 0, 0, 0.34);
  --sidebar-w: 274px;
  --toc-w: 216px;
  --read-max: 920px;
  --fs-base: 15px;
}
html[data-theme="light"] {
  --bg: #f3f6f5;
  --bg-elev: rgba(255, 255, 255, 0.88);
  --bg-solid: #ffffff;
  --bg-soft: rgba(235, 242, 239, 0.9);
  --bg-code: #eef3f1;
  --text: #12201d;
  --text-muted: #536760;
  --border: rgba(15, 118, 110, 0.14);
  --border-strong: rgba(15, 118, 110, 0.28);
  --accent: #c27125;
  --accent-ink: #ffffff;
  --celadon: #0f766e;
  --celadon-soft: rgba(15, 118, 110, 0.11);
  --amber-soft: rgba(194, 113, 37, 0.11);
  --glass-shadow: 0 14px 36px rgba(18, 32, 29, 0.08);
}
html.wide-mode { --read-max: 1180px; }
html.font-lg { --fs-base: 16.5px; }
* { box-sizing: border-box; }
body {
  margin: 0; font-family: "Segoe UI", "PingFang SC", "Microsoft YaHei", system-ui, sans-serif;
  background-color: var(--bg);
  background-image:
    radial-gradient(640px 360px at 14% -4%, rgba(107, 196, 176, 0.11), transparent 70%),
    radial-gradient(520px 320px at 88% 2%, rgba(243, 182, 111, 0.08), transparent 72%);
  background-attachment: fixed;
  color: var(--text); font-size: var(--fs-base); line-height: 1.68;
  -webkit-font-smoothing: antialiased;
}
a { color: var(--celadon); text-decoration: none; }
a:hover { text-decoration: underline; }
.scroll-progress {
  position: fixed; top: 0; left: 0; height: 2px; width: 0%; z-index: 80;
  background: linear-gradient(90deg, var(--celadon), var(--accent));
}
.topbar {
  position: sticky; top: 0; z-index: 45; height: 58px;
  display: flex; align-items: center; justify-content: space-between; gap: 12px;
  padding: 0 22px; background: var(--bg-elev);
  backdrop-filter: blur(18px) saturate(140%); border-bottom: 1px solid var(--border);
}
.brand { display: flex; align-items: center; gap: 10px; font-weight: 700; font-size: 15.5px; color: var(--text); }
.brand img { width: 28px; height: 28px; border-radius: 7px; }
.brand-badge {
  font-size: 11px; padding: 2px 8px; border-radius: 999px; font-family: Consolas, monospace;
  background: var(--amber-soft); color: var(--accent); border: 1px solid var(--border);
}
.top-actions { display: flex; align-items: center; gap: 7px; }
.btn-ui {
  background: var(--bg-soft); color: var(--text); border: 1px solid var(--border);
  border-radius: 9px; padding: 5px 11px; font-size: 12.5px; cursor: pointer;
  display: inline-flex; align-items: center; gap: 5px; transition: border-color .15s, background .15s, color .15s;
}
.btn-ui:hover, .btn-ui.active { border-color: var(--celadon); color: var(--celadon); }
.btn-ui kbd { font-size: 10.5px; padding: 1px 5px; border-radius: 4px; background: var(--bg-code); color: var(--text-muted); border: 1px solid var(--border); }
.menu-btn { display: none; }
.shell {
  max-width: 1560px; margin: 0 auto;
  display: grid; grid-template-columns: var(--sidebar-w) minmax(0, 1fr) var(--toc-w);
}
.sidebar {
  position: sticky; top: 58px; height: calc(100vh - 58px); overflow-y: auto;
  padding: 16px 12px 46px; border-right: 1px solid var(--border); background: var(--bg-elev);
  backdrop-filter: blur(14px);
}
.nav-group { margin-bottom: 16px; }
.nav-heading {
  font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: .07em;
  color: var(--text-muted); margin: 0 10px 6px;
}
.nav-sub { margin: 4px 0; }
.nav-sub > summary {
  cursor: pointer; list-style: none; padding: 5px 10px; border-radius: 7px;
  font-size: 12.5px; font-weight: 600; color: var(--text); display: flex; align-items: center; justify-content: space-between;
}
.nav-sub > summary::-webkit-details-marker { display: none; }
.nav-sub > summary::after { content: "▾"; font-size: 11px; color: var(--text-muted); transition: transform .15s; }
.nav-sub:not([open]) > summary::after { transform: rotate(-90deg); }
.nav-sub-body { padding-left: 8px; border-left: 1px solid var(--border); margin-left: 12px; }
.nav-link {
  display: block; padding: 5px 10px; margin: 2px 0; border-radius: 8px; font-size: 13px;
  color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; transition: background .12s, color .12s;
}
.nav-link:hover { background: var(--celadon-soft); color: var(--text); text-decoration: none; }
.nav-link.active { background: var(--celadon-soft); color: var(--celadon); font-weight: 600; box-shadow: inset 2px 0 0 var(--celadon); }
.main { min-width: 0; width: 100%; max-width: var(--read-max); margin: 0 auto; padding: 30px 42px 72px; }
.eyebrow {
  display: inline-flex; align-items: center; gap: 6px; font-size: 12px; font-weight: 600;
  color: var(--celadon); letter-spacing: .03em; margin-bottom: 6px;
}
.toc {
  position: sticky; top: 58px; height: calc(100vh - 58px); overflow-y: auto;
  padding: 28px 16px; border-left: 1px solid var(--border); font-size: 12.5px;
}
.toc-title { font-weight: 700; font-size: 11.5px; text-transform: uppercase; letter-spacing: .06em; color: var(--text-muted); margin-bottom: 10px; }
.toc a { display: block; padding: 4px 8px; border-left: 2px solid transparent; color: var(--text-muted); line-height: 1.4; }
.toc a.toc-l3 { padding-left: 18px; font-size: 12px; }
.toc a:hover, .toc a.active { color: var(--celadon); border-left-color: var(--celadon); text-decoration: none; }
.toc-top { margin-top: 16px; font-size: 11.5px; color: var(--text-muted); cursor: pointer; display: inline-block; }
h1, h2, h3, h4 { scroll-margin-top: 76px; line-height: 1.3; letter-spacing: -0.01em; }
h1 { font-size: 30px; margin: 0 0 10px; }
h2 { font-size: 20.5px; margin: 34px 0 12px; }
h3 { font-size: 16.5px; margin: 22px 0 8px; }
.anchor-link { opacity: 0; margin-left: -18px; padding-right: 6px; color: var(--text-muted); font-weight: 400; }
h1:hover .anchor-link, h2:hover .anchor-link, h3:hover .anchor-link { opacity: .85; }
.doc-lead p { font-size: 15.8px; color: var(--text-muted); margin: 4px 0 14px; line-height: 1.62; }
.specs-bar { display: flex; flex-wrap: wrap; gap: 8px; margin: 0 0 20px; }
.spec-pill {
  display: inline-flex; align-items: center; gap: 6px; padding: 4px 11px; border-radius: 999px;
  background: var(--bg-soft); border: 1px solid var(--border); font-size: 12px;
}
.spec-pill span { color: var(--text-muted); }
.spec-pill strong { color: var(--celadon); font-weight: 600; font-family: Consolas, monospace; }

/* Ergonomic Containers: Cards, Bento, Tabs, Steps, Details */
.cards-grid { display: grid; gap: 12px; margin: 14px 0 22px; }
.cards-grid.cols-2 { grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); }
.cards-grid.cols-3 { grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); }
.info-card {
  padding: 15px 17px; border-radius: 13px; background: var(--bg-elev);
  border: 1px solid var(--border); box-shadow: inset 0 1px 0 rgba(255,255,255,.04);
}
.info-card-hdr { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 6px; }
.card-badge {
  font-size: 11px; padding: 2px 8px; border-radius: 999px;
  background: var(--amber-soft); color: var(--accent); font-weight: 600;
}
.info-card-body p:first-child, .info-card-body ul:first-child { margin-top: 0; }
.info-card-body p:last-child, .info-card-body ul:last-child { margin-bottom: 0; }

.bento-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px; margin: 14px 0 24px; }
.bento-card {
  display: block; padding: 15px 17px; border-radius: 13px; background: var(--bg-elev);
  border: 1px solid var(--border); color: inherit; transition: border-color .16s, transform .16s, box-shadow .16s;
}
.bento-card:hover { border-color: var(--celadon); transform: translateY(-2px); box-shadow: var(--glass-shadow); text-decoration: none; }
.bento-top { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 6px; }
.bento-tag { font-size: 11px; padding: 2px 8px; border-radius: 999px; background: var(--celadon-soft); color: var(--celadon); font-weight: 600; }
.bento-card p { margin: 0; font-size: 13px; color: var(--text-muted); line-height: 1.5; }

.tabs-box {
  margin: 14px 0 22px; border: 1px solid var(--border); border-radius: 13px;
  background: var(--bg-elev); overflow: hidden;
}
.tabs-bar {
  display: flex; flex-wrap: wrap; gap: 5px; padding: 8px 10px;
  background: var(--bg-soft); border-bottom: 1px solid var(--border);
}
.tab-btn {
  background: transparent; border: none; color: var(--text-muted); font-size: 13px; font-weight: 600;
  padding: 5px 12px; border-radius: 8px; cursor: pointer; transition: color .14s, background .14s;
}
.tab-btn:hover { color: var(--text); }
.tab-btn.active { background: var(--bg-solid); color: var(--celadon); box-shadow: 0 1px 4px rgba(0,0,0,.22); }
.tab-panel { padding: 12px 16px; }
.tab-panel .code-wrap:first-child { margin-top: 2px; }
.tab-panel .code-wrap:last-child { margin-bottom: 2px; }

.steps-rail { margin: 16px 0 24px; padding-left: 16px; border-left: 2px solid var(--border); }
.step-item { position: relative; padding-left: 22px; margin-bottom: 24px; }
.step-num {
  position: absolute; left: -29px; top: 0; width: 24px; height: 24px; border-radius: 999px;
  background: var(--celadon); color: var(--accent-ink); font-weight: 700; font-size: 12.5px;
  display: flex; align-items: center; justify-content: center;
}
.step-content h3 { margin-top: 0; }

.doc-details {
  margin: 14px 0 20px; border: 1px solid var(--border); border-radius: 11px;
  background: var(--bg-elev); overflow: hidden;
}
.doc-details summary {
  padding: 10px 14px; font-weight: 600; font-size: 13.5px; cursor: pointer; background: var(--bg-soft);
}
.doc-details-body { padding: 12px 16px; }

.inline-filter {
  width: 100%; padding: 10px 14px; border-radius: 11px; border: 1px solid var(--border);
  background: var(--bg-elev); color: var(--text); font-size: 14px; margin: 8px 0 14px; outline: none;
}
.inline-filter:focus { border-color: var(--celadon); box-shadow: 0 0 0 3px var(--celadon-soft); }

/* Code & Tables & Alerts */
code {
  font-family: "JetBrains Mono", "Cascadia Code", Consolas, monospace; font-size: 0.87em;
  background: var(--bg-soft); padding: 2px 5px; border-radius: 5px; border: 1px solid var(--border);
}
.code-wrap {
  margin: 14px 0; border-radius: 11px; border: 1px solid var(--border);
  background: var(--bg-code); overflow: hidden;
}
.code-head {
  display: flex; justify-content: space-between; align-items: center;
  padding: 5px 12px; background: var(--bg-soft); border-bottom: 1px solid var(--border); font-size: 11.5px;
}
.code-lang { color: var(--text-muted); font-family: Consolas, monospace; }
.copy-btn {
  background: var(--bg-solid); color: var(--text-muted); border: 1px solid var(--border);
  border-radius: 7px; padding: 2px 9px; font-size: 11.5px; cursor: pointer;
}
.copy-btn:hover { color: var(--celadon); border-color: var(--celadon); }
pre { margin: 0; padding: 13px 15px; overflow-x: auto; font-size: 12.8px; line-height: 1.55; }
pre code { background: none; border: none; padding: 0; font-size: inherit; }
.tok-kw { color: #ff8e86; } .tok-ty { color: #78d8c4; } .tok-str { color: #f3b66f; }
.tok-com { color: #748b83; font-style: italic; } .tok-num { color: #f6d58e; } .tok-attr { color: #b7a8ff; }
html[data-theme="light"] .tok-kw { color: #b91c1c; } html[data-theme="light"] .tok-ty { color: #0f766e; }
html[data-theme="light"] .tok-str { color: #b45309; } html[data-theme="light"] .tok-com { color: #64748b; }
html[data-theme="light"] .tok-num { color: #9a3412; } html[data-theme="light"] .tok-attr { color: #6d28d9; }

.table-wrap { overflow-x: auto; margin: 14px 0; border: 1px solid var(--border); border-radius: 11px; background: var(--bg-elev); }
table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
th, td { padding: 9px 12px; border-bottom: 1px solid var(--border); text-align: left; }
th { background: var(--bg-soft); font-weight: 600; font-size: 12.5px; color: var(--text-muted); }
tr:last-child td { border-bottom: none; }

.callout {
  margin: 16px 0; padding: 12px 15px; border-radius: 11px;
  border: 1px solid var(--border); border-left-width: 3px; background: var(--bg-elev);
}
.callout-title { font-weight: 700; font-size: 12.5px; margin-bottom: 3px; }
.callout-note { border-left-color: #38bdf8; } .callout-note .callout-title { color: #38bdf8; }
.callout-tip { border-left-color: var(--celadon); } .callout-tip .callout-title { color: var(--celadon); }
.callout-important { border-left-color: var(--accent); } .callout-important .callout-title { color: var(--accent); }
.callout-warning { border-left-color: #fbbf24; } .callout-warning .callout-title { color: #fbbf24; }
.callout-caution { border-left-color: #f87171; } .callout-caution .callout-title { color: #f87171; }

.doc-figure { margin: 16px 0; text-align: center; }
.doc-figure img { max-width: 100%; max-height: 420px; border-radius: 11px; border: 1px solid var(--border); }
.doc-figure figcaption { margin-top: 6px; font-size: 12px; color: var(--text-muted); }
svg.arch-svg { width: 100%; height: auto; display: block; margin: 14px 0; }

/* Mineral-Glaze Interactive Instrument Studio */
.pg-mount { margin: 18px 0 28px; }
.pg-card {
  border-radius: 16px; border: 1px solid var(--border-strong); background: var(--bg-elev);
  backdrop-filter: blur(20px) saturate(140%); overflow: hidden; box-shadow: var(--glass-shadow);
}
.pg-bar {
  display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px;
  padding: 11px 16px; background: var(--bg-soft); border-bottom: 1px solid var(--border);
}
.pg-title-wrap { display: flex; align-items: center; gap: 9px; flex-wrap: wrap; font-size: 13.5px; }
.pg-dot { width: 8px; height: 8px; border-radius: 999px; background: var(--celadon); box-shadow: 0 0 10px var(--celadon); }
.pg-sub { font-size: 12px; color: var(--text-muted); }
.pg-bar-actions { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
.pg-code-btn, .pg-reset-btn {
  border: 1px solid var(--border); background: var(--bg-solid); color: var(--text-muted);
  border-radius: 999px; padding: 4px 11px; font-size: 11.5px; font-weight: 600; cursor: pointer;
  transition: border-color .15s, color .15s, background .15s;
}
.pg-code-btn.active, .pg-code-btn:hover, .pg-reset-btn:hover { border-color: var(--accent); color: var(--accent); }
.pg-profile-bar {
  display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px;
  padding: 9px 16px; border-bottom: 1px solid var(--border); background: rgba(0, 0, 0, 0.14);
}
html[data-theme="light"] .pg-profile-bar { background: rgba(15, 118, 110, 0.04); }
.pg-pill-bar { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
.pg-pill {
  border: 1px solid var(--border); background: var(--bg-solid); color: var(--text-muted);
  border-radius: 999px; padding: 4px 11px; font-size: 11.5px; font-weight: 600; cursor: pointer;
  display: inline-flex; align-items: center; gap: 5px; transition: all .15s;
}
.pg-pill:hover { border-color: var(--celadon); color: var(--text); }
.pg-pill.active { background: var(--celadon); color: var(--accent-ink); border-color: var(--celadon); box-shadow: 0 2px 10px rgba(107, 196, 176, .28); }
.pg-pill.amber.active { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); box-shadow: 0 2px 10px rgba(243, 182, 111, .28); }
.pg-pill small { opacity: .78; font-family: Consolas, monospace; font-size: 10.5px; }

.pg-body { padding: 18px; }
.pg-code-slot {
  padding: 0 18px 18px; border-top: 1px solid var(--border); background: rgba(0, 0, 0, 0.08);
}
html[data-theme="light"] .pg-code-slot { background: rgba(15, 118, 110, 0.03); }
.pg-code-slot .code-wrap { margin: 14px 0 0; }
.pg-split-stage { display: grid; grid-template-columns: minmax(320px, 1.3fr) minmax(240px, 0.7fr); gap: 20px; align-items: start; }
.pg-stage-left { display: flex; flex-direction: column; align-items: center; gap: 12px; }
.pg-ctrl-pane { display: flex; flex-direction: column; gap: 11px; }
.pg-ctrl-card {
  padding: 12px 14px; border-radius: 12px; background: var(--bg-soft); border: 1px solid var(--border);
  display: flex; flex-direction: column; gap: 9px;
}
.pg-ctrl-title { font-size: 11.5px; font-weight: 700; color: var(--text-muted); letter-spacing: .04em; text-transform: uppercase; }
.pg-action-btn {
  border: 1px solid var(--border); background: var(--bg-solid); color: var(--text);
  border-radius: 9px; padding: 6px 11px; font-size: 12px; font-weight: 600; cursor: pointer; transition: all .14s;
}
.pg-action-btn:hover { border-color: var(--celadon); color: var(--celadon); }
.pg-action-btn.primary { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
.pg-action-btn.danger { border-color: #f87171; color: #f87171; }
.pg-range-wrap { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--text-muted); }
.pg-range-hdr { display: flex; justify-content: space-between; align-items: center; }
.pg-range-hdr b { color: var(--celadon); font-family: Consolas, monospace; }
input[type="range"].pg-slider {
  -webkit-appearance: none; appearance: none; width: 100%; height: 6px; border-radius: 999px;
  background: var(--border-strong); outline: none; cursor: pointer;
}
input[type="range"].pg-slider::-webkit-slider-thumb {
  -webkit-appearance: none; appearance: none; width: 16px; height: 16px; border-radius: 999px;
  background: var(--celadon); border: 2px solid var(--bg-solid); box-shadow: 0 0 8px rgba(107,196,176,.5); cursor: pointer;
}

/* 7 Authentic Physical Hardware Device Bezels */
.hw-chassis { display: flex; flex-direction: column; align-items: center; gap: 10px; max-width: 100%; }
.hw-frame {
  position: relative; display: inline-flex; flex-direction: column; align-items: center; justify-content: center;
  max-width: 100%; transition: all .22s ease;
}
.hw-optics { display: block; max-width: 100%; height: auto; pointer-events: none; position: relative; z-index: 1; }
.hw-canvas {
  position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; z-index: 2;
  display: block; cursor: crosshair; touch-action: none;
}
.hw-screen-cavity { position: relative; display: inline-block; overflow: hidden; line-height: 0; }
.hw-screen-cavity::after {
  content: ""; position: absolute; inset: 0; z-index: 4; pointer-events: none;
  background: linear-gradient(138deg, rgba(255,255,255,.075) 0%, transparent 40%, rgba(0,0,0,.14) 100%);
}
.hw-meta-plate {
  position: absolute; bottom: 5px; right: 14px; font-size: 9.5px; letter-spacing: .12em;
  font-family: Consolas, monospace; opacity: .58; pointer-events: none; text-transform: uppercase;
}

/* 0: IPS RGB565 - Brushed CNC aluminum industrial HMI faceplate */
.hw-frame.hw-ips {
  padding: 18px 22px 24px; border-radius: 16px;
  background:
    radial-gradient(circle at 12px 12px, #859490 0, #3d4845 3.5px, transparent 4.5px),
    radial-gradient(circle at calc(100% - 12px) 12px, #859490 0, #3d4845 3.5px, transparent 4.5px),
    radial-gradient(circle at 12px calc(100% - 12px), #859490 0, #3d4845 3.5px, transparent 4.5px),
    radial-gradient(circle at calc(100% - 12px) calc(100% - 12px), #859490 0, #3d4845 3.5px, transparent 4.5px),
    repeating-linear-gradient(90deg, rgba(255,255,255,.018) 0 1px, transparent 1px 4px),
    linear-gradient(160deg, #27312f, #141b1a 75%);
  border: 2px solid #41524e;
  box-shadow: 0 20px 44px rgba(0,0,0,.55), inset 0 1px 0 rgba(255,255,255,.16);
}
.hw-frame.hw-ips .hw-screen-cavity {
  border-radius: 6px; border: 2px solid #050808; background: #070b0b;
  box-shadow: inset 0 2px 8px rgba(0,0,0,.75);
}
.hw-frame.hw-ips .hw-meta-plate { color: #b8ccc6; }

/* 1: QSPI AMOLED - 2.5D curved obsidian glass enclosure */
.hw-frame.hw-amoled {
  padding: 14px 16px 20px; border-radius: 24px;
  background: linear-gradient(155deg, #1b1e23, #07080a 72%);
  border: 2px solid #353b45;
  box-shadow: 0 22px 48px rgba(0,0,0,.65), inset 0 2px 3px rgba(255,255,255,.18);
}
.hw-frame.hw-amoled .hw-screen-cavity {
  border-radius: 14px; background: #000000; border: 1px solid #000000;
  box-shadow: 0 0 0 1px rgba(255,255,255,.06);
}
.hw-frame.hw-amoled .hw-meta-plate { color: #94a3b8; }

/* 2: GC9A01 Round Watch / Rotary Knob Bezel */
.hw-frame.hw-round {
  padding: 20px; border-radius: 50%;
  background:
    repeating-conic-gradient(from 0deg, rgba(255,255,255,.08) 0deg 2deg, transparent 2deg 6deg),
    radial-gradient(circle at 35% 30%, #434c54, #1b2024 72%, #0e1114);
  border: 3px solid #59656f;
  box-shadow: 0 22px 46px rgba(0,0,0,.62), inset 0 2px 6px rgba(255,255,255,.22);
}
.hw-frame.hw-round .hw-screen-cavity {
  border-radius: 50%; background: #050708; border: 3px solid #090b0d;
  box-shadow: inset 0 0 14px rgba(0,0,0,.85);
}
.hw-frame.hw-round .hw-meta-plate { bottom: 6px; right: auto; left: 50%; transform: translateX(-50%); color: #cbd5e1; }

/* 3: 4bpp Grayscale OLED Instrument Bezel */
.hw-frame.hw-gray4 {
  padding: 16px 20px 22px; border-radius: 14px;
  background: linear-gradient(170deg, #2a2f35, #181c20);
  border: 2px solid #48515c;
  box-shadow: 0 18px 36px rgba(0,0,0,.52), inset 0 1px 0 rgba(255,255,255,.15);
}
.hw-frame.hw-gray4 .hw-screen-cavity {
  border-radius: 4px; background: #08090b; border: 2px solid #050607;
}
.hw-frame.hw-gray4 .hw-meta-plate { color: #9ca3af; }

/* 4: 0.96" I2C OLED - Iconic Royal-Blue 4-pin FR4 PCB Breakout */
.hw-frame.hw-oled {
  padding: 30px 18px 24px; border-radius: 10px;
  background:
    radial-gradient(circle at 12px 12px, #091311 0 3px, #d9b25f 3.5px 6px, transparent 6.5px),
    radial-gradient(circle at calc(100% - 12px) 12px, #091311 0 3px, #d9b25f 3.5px 6px, transparent 6.5px),
    radial-gradient(circle at 12px calc(100% - 12px), #091311 0 3px, #d9b25f 3.5px 6px, transparent 6.5px),
    radial-gradient(circle at calc(100% - 12px) calc(100% - 12px), #091311 0 3px, #d9b25f 3.5px 6px, transparent 6.5px),
    linear-gradient(180deg, #1049a8, #0b3680 80%, #092b66);
  border: 2px solid #2b67c7;
  box-shadow: 0 20px 44px rgba(3, 18, 52, 0.58), inset 0 1px 0 rgba(180,215,255,.25);
}
.hw-oled-hdr {
  position: absolute; top: 6px; left: 50%; transform: translateX(-50%);
  display: flex; gap: 13px; align-items: center; font-family: Consolas, monospace;
  font-size: 9px; font-weight: 700; color: rgba(255,255,255,.92); letter-spacing: .04em;
}
.hw-oled-pin { display: inline-flex; flex-direction: column; align-items: center; gap: 2px; }
.hw-oled-pin i {
  display: block; width: 7px; height: 7px; border-radius: 50%;
  background: #232830; border: 1.5px solid #e2bc67;
}
.hw-oled-fpc {
  position: absolute; bottom: 0; left: 50%; transform: translateX(-50%);
  width: 62px; height: 15px; border-radius: 3px 3px 0 0;
  background: linear-gradient(180deg, #b86f18, #8c4f0a);
  border: 1px solid #d48c2e; border-bottom: none;
  box-shadow: inset 0 2px 4px rgba(0,0,0,.35);
}
.hw-frame.hw-oled .hw-screen-cavity {
  border-radius: 4px; background: #030508;
  border: 6px solid #090c12;
  box-shadow: 0 2px 8px rgba(0,0,0,.65), inset 0 0 0 1px rgba(255,255,255,.06);
}
.hw-frame.hw-oled .hw-meta-plate { bottom: 4px; right: 20px; color: rgba(220,235,255,.82); }

/* 5: ST7565 Industrial FSTN Transflective LCD Clamp */
.hw-frame.hw-st7565 {
  padding: 16px 20px 22px; border-radius: 10px;
  background: linear-gradient(165deg, #b8c2be, #899490 85%);
  border: 2px solid #596360;
  box-shadow: 0 16px 34px rgba(0,0,0,.42), inset 0 2px 2px rgba(255,255,255,.55);
}
.hw-frame.hw-st7565 .hw-screen-cavity {
  background: #9bbc0f; border: 3px solid #2a3318; border-radius: 3px;
  box-shadow: inset 0 2px 10px rgba(20, 32, 8, 0.35);
}
.hw-frame.hw-st7565 .hw-meta-plate { color: #1f2b27; }

/* 6: SSD1680 E-Ink Matte Reader Frame */
.hw-frame.hw-eink {
  padding: 16px 20px 22px; border-radius: 12px;
  background: linear-gradient(170deg, #eae5db, #d5cfc3);
  border: 2px solid #bab3a5;
  box-shadow: 0 16px 34px rgba(0,0,0,.34), inset 0 1px 0 rgba(255,255,255,.75);
}
.hw-frame.hw-eink .hw-screen-cavity {
  background: #ece8df; border: 2px solid #a29b8e; border-radius: 3px;
}
.hw-frame.hw-eink .hw-screen-cavity::after { opacity: .22; }
.hw-frame.hw-eink .hw-meta-plate { color: #544f46; }

/* Tactile Rotary & Hardware Controls Strip */
.hw-controls-strip {
  display: flex; align-items: center; gap: 6px; flex-wrap: wrap; justify-content: center;
  padding: 6px 10px; border-radius: 999px; background: var(--bg-soft); border: 1px solid var(--border);
}
.hw-key {
  border: 1px solid var(--border); background: var(--bg-solid); color: var(--text);
  border-radius: 999px; padding: 3px 10px; font-size: 11.5px; font-weight: 600; cursor: pointer; transition: all .12s;
}
.hw-key:hover { border-color: var(--celadon); color: var(--celadon); }
.hw-key.ok { background: var(--accent); color: var(--accent-ink); border-color: var(--accent); }
.hw-key.b1 { background: #2563eb; color: #eff6ff; border-color: #3b82f6; }
.hw-key.b1:hover { border-color: #93c5fd; color: #ffffff; }
.hw-key.b1:active { transform: scale(0.95); }
.hw-dial {
  width: 28px; height: 28px; border-radius: 50%; border: 2px solid var(--celadon);
  background: radial-gradient(circle at 35% 35%, #374b46, #131c1a);
  cursor: grab; position: relative; display: inline-flex; align-items: center; justify-content: center;
}
.hw-dial::after {
  content: ""; position: absolute; top: 3px; width: 3px; height: 6px; border-radius: 2px; background: var(--accent);
}
.pg-telem {
  display: flex; flex-wrap: wrap; gap: 6px; justify-content: center; font-size: 11px; font-family: Consolas, monospace;
}
.pg-telem-chip {
  padding: 3px 8px; border-radius: 999px; background: var(--bg-soft); border: 1px solid var(--border); color: var(--text-muted);
}
.pg-telem-chip b { color: var(--celadon); }

/* Hero Showcase Fixed Grid & Tight Screen Aperture Hotspots */
.hero-stage {
  display: grid; grid-template-columns: minmax(320px, 470px) minmax(260px, 1fr);
  gap: 24px; align-items: center;
}
.hero-bezel-wrap {
  min-height: 310px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
}
.screen-aperture {
  position: relative; display: inline-block; line-height: 0; border-radius: 4px; overflow: hidden;
}
.screen-aperture img {
  display: block; max-height: 300px; max-width: 100%; width: auto; height: auto;
}
.hero-spots {
  position: absolute; inset: 0; z-index: 3; pointer-events: none;
}
.hotspot {
  position: absolute; transform: translate(-50%, -50%); width: 22px; height: 22px; border-radius: 999px;
  pointer-events: auto; z-index: 1;
  background: var(--accent); color: #111; border: 2px solid #fff; font-weight: 700; font-size: 13px; cursor: pointer;
  line-height: 18px; padding: 0; box-shadow: 0 2px 8px rgba(0,0,0,.45); transition: transform .14s, background .14s;
}
.hotspot.active { background: var(--celadon); transform: translate(-50%, -50%) scale(1.18); }
.hero-res-badge { font-size: 11px; font-family: Consolas, monospace; color: var(--text-muted); }
.hero-tags { display: flex; flex-wrap: wrap; gap: 6px; margin: 10px 0; }
.pg-mini-tag { font-size: 11.5px; padding: 2px 9px; border-radius: 999px; background: var(--celadon-soft); color: var(--celadon); font-family: Consolas, monospace; }
.hero-spot-note { font-size: 12.5px; padding: 9px 12px; border-radius: 9px; background: var(--bg-soft); border: 1px solid var(--border); }

/* X-Ray & DMA Visualizers */
.xray-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 6px; }
.xray-cell {
  padding: 6px 8px; border-radius: 8px; background: var(--bg-code); border: 1px solid var(--border);
  font-family: Consolas, monospace; font-size: 11.5px;
}
.xray-cell b { color: var(--accent); }
.band-row {
  padding: 4px 10px; margin: 4px 0; border-radius: 7px; font-size: 11.5px; font-family: Consolas, monospace;
  border: 1px solid var(--border); display: flex; justify-content: space-between;
}
.band-row.dirty { border-color: var(--accent); color: var(--accent); background: var(--amber-soft); }

.bar-stat { margin-bottom: 10px; }
.bar-top { display: flex; justify-content: space-between; font-size: 12px; margin-bottom: 4px; }
.bar-track { height: 10px; border-radius: 999px; background: var(--bg-soft); overflow: hidden; border: 1px solid var(--border); }
.bar-fill { height: 100%; border-radius: 999px; transition: width .2s; }
.bar-fill.amber { background: var(--accent); } .bar-fill.celadon { background: var(--celadon); } .bar-fill.zero { width: 0%; }

.pager { margin-top: 44px; padding-top: 20px; border-top: 1px solid var(--border); display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.pager a { display: block; padding: 12px 15px; border: 1px solid var(--border); border-radius: 11px; background: var(--bg-elev); }
.pager a:hover { border-color: var(--celadon); text-decoration: none; }
.pager small { display: block; color: var(--text-muted); font-size: 11.5px; }

.toast-bar {
  position: fixed; bottom: 20px; right: 20px; z-index: 90; padding: 8px 14px; border-radius: 9px;
  background: var(--bg-solid); border: 1px solid var(--celadon); color: var(--text); font-size: 13px;
  opacity: 0; transform: translateY(8px); transition: opacity .18s, transform .18s; pointer-events: none;
}
.toast-bar.show { opacity: 1; transform: none; }

.search-backdrop {
  display: none; position: fixed; inset: 0; z-index: 70;
  background: rgba(0,0,0,.58); backdrop-filter: blur(6px); align-items: flex-start; justify-content: center; padding-top: 10vh;
}
.search-backdrop.open { display: flex; }
.search-modal {
  width: min(660px, 92vw); max-height: 76vh; display: flex; flex-direction: column;
  background: var(--bg-solid); border: 1px solid var(--border-strong); border-radius: 15px; overflow: hidden;
  box-shadow: 0 24px 56px rgba(0,0,0,.5);
}
.search-modal input {
  width: 100%; padding: 14px 16px; border: none; border-bottom: 1px solid var(--border);
  background: transparent; color: var(--text); font-size: 15px; outline: none;
}
.search-results { overflow-y: auto; padding: 8px; }
.search-item { display: block; padding: 10px 12px; border-radius: 9px; }
.search-item:hover, .search-item.active { background: var(--celadon-soft); text-decoration: none; }
.search-item mark { background: var(--amber-soft); color: var(--accent); border-radius: 3px; padding: 0 2px; }
.search-item-title { font-weight: 600; font-size: 13.5px; }
.search-item-snippet { font-size: 12px; color: var(--text-muted); margin-top: 2px; }

@media (max-width: 1120px) {
  .shell { grid-template-columns: var(--sidebar-w) minmax(0, 1fr); }
  .toc { display: none; }
}
@media (max-width: 900px) {
  .pg-split-stage, .hero-stage { grid-template-columns: 1fr; }
}
@media (max-width: 840px) {
  .shell { grid-template-columns: 1fr; }
  .menu-btn { display: inline-flex; }
  .sidebar { display: none; position: fixed; top: 58px; left: 0; z-index: 50; width: min(300px, 86vw); }
  .sidebar.open { display: block; }
  .main { padding: 20px 18px 54px; }
}
""".lstrip()


APP_JS = r"""
(function() {
  const root = document.documentElement;
  const savedTheme = localStorage.getItem('liuli_doc_theme');
  if (savedTheme) {
    root.setAttribute('data-theme', savedTheme);
  } else if (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) {
    root.setAttribute('data-theme', 'light');
  }
  if (localStorage.getItem('liuli_doc_wide') === '1') root.classList.add('wide-mode');
  if (localStorage.getItem('liuli_doc_fontlg') === '1') root.classList.add('font-lg');

  window.toggleDocTheme = function() {
    const next = root.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
    root.setAttribute('data-theme', next);
    localStorage.setItem('liuli_doc_theme', next);
  };
  window.toggleWideMode = function(btn) {
    const on = root.classList.toggle('wide-mode');
    localStorage.setItem('liuli_doc_wide', on ? '1' : '0');
    if (btn) btn.classList.toggle('active', on);
  };
  window.toggleFontComfort = function(btn) {
    const on = root.classList.toggle('font-lg');
    localStorage.setItem('liuli_doc_fontlg', on ? '1' : '0');
    if (btn) btn.classList.toggle('active', on);
  };
  window.toggleSidebar = function() {
    document.getElementById('sidebar').classList.toggle('open');
  };

  window.showToast = function(msg) {
    let t = document.getElementById('docToast');
    if (!t) {
      t = document.createElement('div');
      t.id = 'docToast';
      t.className = 'toast-bar';
      document.body.appendChild(t);
    }
    t.textContent = msg;
    t.classList.add('show');
    clearTimeout(window._toastTid);
    window._toastTid = setTimeout(() => t.classList.remove('show'), 1800);
  };

  window.copyCode = function(btn) {
    const code = btn.closest('.code-wrap').querySelector('pre code').innerText;
    if (navigator.clipboard) {
      navigator.clipboard.writeText(code).then(() => {
        btn.textContent = '已复制 ✓';
        setTimeout(() => { btn.textContent = '复制'; }, 1400);
      });
    }
  };

  document.addEventListener('DOMContentLoaded', () => {
    // Preserve sidebar scroll position & accordion groups across navigation
    const sb = document.getElementById('sidebar');
    if (sb) {
      let fromSb = false;
      try {
        fromSb = sessionStorage.getItem('liuli_nav_from_sidebar') === '1';
        sessionStorage.removeItem('liuli_nav_from_sidebar');
        const y = sessionStorage.getItem('liuli_sidebar_scroll');
        if (fromSb && y !== null) {
          sb.scrollTop = parseInt(y, 10) || 0;
        }
      } catch (_) {}

      const activeLink = sb.querySelector('.nav-link.active');
      if (activeLink && !fromSb) {
        const savedY = (() => { try { return sessionStorage.getItem('liuli_sidebar_scroll'); } catch (_) { return null; } })();
        if (savedY === null) {
          activeLink.scrollIntoView({ block: 'center' });
        } else {
          sb.scrollTop = parseInt(savedY, 10) || 0;
          const sr = sb.getBoundingClientRect();
          const ar = activeLink.getBoundingClientRect();
          if (ar.top < sr.top || ar.bottom > sr.bottom) {
            activeLink.scrollIntoView({ block: 'center' });
          }
        }
      }

      sb.addEventListener('scroll', () => {
        try { sessionStorage.setItem('liuli_sidebar_scroll', String(sb.scrollTop)); } catch (_) {}
      }, { passive: true });

      sb.querySelectorAll('details[data-sub-id]').forEach((det) => {
        det.addEventListener('toggle', () => {
          try {
            const map = JSON.parse(sessionStorage.getItem('liuli_nav_subs') || '{}');
            map[det.getAttribute('data-sub-id')] = det.open;
            sessionStorage.setItem('liuli_nav_subs', JSON.stringify(map));
          } catch (_) {}
        });
      });

      sb.querySelectorAll('a.nav-link').forEach((lnk) => {
        const markFromSb = () => {
          try {
            sessionStorage.setItem('liuli_sidebar_scroll', String(sb.scrollTop));
            sessionStorage.setItem('liuli_nav_from_sidebar', '1');
          } catch (_) {}
        };
        lnk.addEventListener('mousedown', markFromSb);
        lnk.addEventListener('click', markFromSb);
      });
    }

    // Top scroll progress bar & Scroll-Spy TOC
    const bar = document.getElementById('scrollProgress');
    const tocLinks = Array.from(document.querySelectorAll('.toc a[href^="#"]'));
    const headings = tocLinks.map((a) => document.getElementById(a.getAttribute('href').slice(1))).filter(Boolean);
    function onScroll() {
      const doc = document.documentElement;
      const max = (doc.scrollHeight - doc.clientHeight) || 1;
      if (bar) bar.style.width = Math.min(100, (window.scrollY / max) * 100) + '%';
      let cur = headings[0];
      for (const h of headings) {
        if (h.getBoundingClientRect().top <= 110) cur = h;
      }
      tocLinks.forEach((a) => a.classList.toggle('active', cur && a.getAttribute('href') === '#' + cur.id));
    }
    window.addEventListener('scroll', onScroll, { passive: true });
    onScroll();

    // Synced Tabs (if user clicks "2. 事件响应" in one box, remember preference)
    document.querySelectorAll('.tabs-box').forEach((box) => {
      const btns = box.querySelectorAll('.tab-btn');
      const panels = box.querySelectorAll('.tab-panel');
      btns.forEach((btn) => {
        btn.addEventListener('click', () => {
          const idx = btn.getAttribute('data-tidx');
          btns.forEach((b) => b.classList.toggle('active', b === btn));
          panels.forEach((p) => {
            const on = p.getAttribute('data-pidx') === idx;
            p.classList.toggle('active', on);
            if (on) p.removeAttribute('hidden'); else p.setAttribute('hidden', '');
          });
        });
      });
    });

    // Anchor copy toast
    document.querySelectorAll('.anchor-link').forEach((a) => {
      a.addEventListener('click', () => {
        if (navigator.clipboard) {
          navigator.clipboard.writeText(location.href.split('#')[0] + a.getAttribute('href'));
          window.showToast('小节链接已复制');
        }
      });
    });

    // Live inline filter for cards & table rows
    document.querySelectorAll('[data-filter-input]').forEach((inp) => {
      const items = document.querySelectorAll('[data-filterable]');
      inp.addEventListener('input', () => {
        const q = inp.value.trim().toLowerCase();
        items.forEach((el) => {
          const ok = !q || el.innerText.toLowerCase().includes(q);
          el.style.display = ok ? '' : 'none';
        });
      });
    });

    // Persistent interactive checkboxes on porting signoff
    document.querySelectorAll('[data-signoff-list]').forEach((ul, lidx) => {
      const pageKey = 'liuli_signoff_' + location.pathname + '_' + lidx;
      let saved = {};
      try { saved = JSON.parse(localStorage.getItem(pageKey) || '{}'); } catch (_) {}
      ul.querySelectorAll('.interactive-chk').forEach((chk, idx) => {
        if (saved[idx] !== undefined) chk.checked = !!saved[idx];
        chk.addEventListener('change', () => {
          saved[idx] = chk.checked;
          localStorage.setItem(pageKey, JSON.stringify(saved));
        });
      });
    });
  });

  // Command Palette Search (Cmd/Ctrl+K or /)
  const backdrop = document.getElementById('searchBackdrop');
  const input = document.getElementById('searchInput');
  const list = document.getElementById('searchResults');
  const prefix = root.getAttribute('data-root') || '';
  let selIdx = 0;

  function escHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  }
  window.openSearch = function() {
    backdrop.classList.add('open');
    input.focus();
    selIdx = 0;
    renderResults(input.value);
  };
  window.closeSearch = function() { backdrop.classList.remove('open'); };
  backdrop.addEventListener('click', (e) => { if (e.target === backdrop) closeSearch(); });

  document.addEventListener('keydown', (e) => {
    const inField = document.activeElement && ['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement.tagName);
    if ((e.key === '/' && !inField) || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k')) {
      e.preventDefault();
      openSearch();
      return;
    }
    if (backdrop.classList.contains('open')) {
      const items = list.querySelectorAll('.search-item');
      if (e.key === 'Escape') { closeSearch(); return; }
      if (e.key === 'ArrowDown' && items.length) { e.preventDefault(); selIdx = (selIdx + 1) % items.length; updateSel(items); }
      else if (e.key === 'ArrowUp' && items.length) { e.preventDefault(); selIdx = (selIdx + items.length - 1) % items.length; updateSel(items); }
      else if (e.key === 'Enter' && items[selIdx]) { e.preventDefault(); location.href = items[selIdx].getAttribute('href'); }
      return;
    }
    if (!inField && (e.key === '[' || e.key === ']')) {
      const pagerLinks = document.querySelectorAll('.pager a');
      const target = e.key === '[' ? document.querySelector('.pager a[data-dir="prev"]') : document.querySelector('.pager a[data-dir="next"]');
      if (target) location.href = target.getAttribute('href');
    }
  });

  function updateSel(items) {
    items.forEach((it, i) => {
      it.classList.toggle('active', i === selIdx);
      if (i === selIdx) it.scrollIntoView({ block: 'nearest' });
    });
  }

  input.addEventListener('input', () => { selIdx = 0; renderResults(input.value); });

  function renderResults(q) {
    const idx = window.LIULI_DOC_INDEX || [];
    const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const hits = [];
    for (const item of idx) {
      const hay = (item.title + ' ' + item.headings + ' ' + item.text).toLowerCase();
      if (!terms.length || terms.every((t) => hay.includes(t))) hits.push(item);
      if (hits.length >= 16) break;
    }
    if (!hits.length) {
      list.innerHTML = '<div style="padding:14px;color:var(--text-muted)">未找到匹配的文档章节、控件或 API</div>';
      return;
    }
    list.innerHTML = hits.map((item, i) => {
      let titleH = escHtml(item.section + ' · ' + item.title);
      let snipH = escHtml(item.text.slice(0, 120));
      for (const t of terms) {
        const re = new RegExp('(' + t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + ')', 'gi');
        titleH = titleH.replace(re, '<mark>$1</mark>');
        snipH = snipH.replace(re, '<mark>$1</mark>');
      }
      return `<a class="search-item${i === 0 ? ' active' : ''}" href="${escHtml(prefix + item.url)}">
        <div class="search-item-title">${titleH}</div>
        <div class="search-item-snippet">${snipH}...</div>
      </a>`;
    }).join('');
  }
})();
""".lstrip()


def build_sidebar_html(nav: list[NavEntry], active_rel: str, prefix: str) -> str:
    # Preserve order of sections, then subgroups inside each section
    sections: list[tuple[str, list[NavEntry]]] = []
    for item in nav:
        if not sections or sections[-1][0] != item.section:
            sections.append((item.section, [item]))
        else:
            sections[-1][1].append(item)

    parts: list[str] = []
    for sec_name, sec_items in sections:
        parts.append(f'<div class="nav-group"><div class="nav-heading">{html.escape(sec_name)}</div>')
        subgroups: list[tuple[str, list[NavEntry]]] = []
        for it in sec_items:
            if not subgroups or subgroups[-1][0] != it.subgroup:
                subgroups.append((it.subgroup, [it]))
            else:
                subgroups[-1][1].append(it)
        for sub_name, sub_items in subgroups:
            if not sub_name:
                for it in sub_items:
                    href = prefix + Path(it.rel_md).with_suffix(".html").as_posix()
                    cls = "nav-link active" if it.rel_md == active_rel else "nav-link"
                    parts.append(f'<a class="{cls}" href="{html.escape(href, quote=True)}">{html.escape(it.title)}</a>')
            else:
                sub_id = f"{sec_name}::{sub_name}"
                parts.append(
                    f'<details class="nav-sub" data-sub-id="{html.escape(sub_id, quote=True)}" open>'
                    f'<summary>{html.escape(sub_name)}</summary><div class="nav-sub-body">'
                )
                for it in sub_items:
                    href = prefix + Path(it.rel_md).with_suffix(".html").as_posix()
                    cls = "nav-link active" if it.rel_md == active_rel else "nav-link"
                    parts.append(f'<a class="{cls}" href="{html.escape(href, quote=True)}">{html.escape(it.title)}</a>')
                parts.append("</div></details>")
        parts.append("</div>")
    return "".join(parts)


def render_demos_js() -> str:
    board_dir = ROOT / "boards/nucleo-u545re-q"
    manifest = tomllib.loads((board_dir / "Cargo.toml").read_text(encoding="utf-8"))
    profile = json.dumps(manifest["package"]["metadata"]["b1"])
    adapter = (board_dir / "b1.mjs").read_text(encoding="utf-8").replace("export function attachB1", "function attachB1")
    source = DEMOS_SRC.read_text(encoding="utf-8")
    return source.replace("/* U545_B1_PROFILE */ null", profile).replace("  /* U545_B1_ADAPTER */", adapter.rstrip())


def build_site(nav: list[NavEntry]) -> dict[Path, list[tuple[int, str, str]]]:
    if SITE_DIR.exists():
        shutil.rmtree(SITE_DIR)
    SITE_DIR.mkdir(parents=True, exist_ok=True)
    (SITE_DIR / "style.css").write_text(STYLE_CSS, encoding="utf-8", newline="\n")
    (SITE_DIR / "app.js").write_text(APP_JS, encoding="utf-8", newline="\n")

    if DEMOS_SRC.is_file():
        (SITE_DIR / "demos.js").write_text(render_demos_js(), encoding="utf-8", newline="\n")
    dst_ast = SITE_DIR / "assets"
    dst_ast.mkdir(parents=True, exist_ok=True)
    if ASSETS_SRC_DIR.is_dir():
        for asset in ASSETS_SRC_DIR.iterdir():
            if asset.is_file() and asset.suffix.lower() in {".svg", ".js", ".png"}:
                shutil.copy2(asset, dst_ast / asset.name)
    pkg_dirs = workspace_pkg_dirs(ROOT)
    liuli_web_dir = pkg_dirs.get("liuli-web")
    if liuli_web_dir and (liuli_web_dir / "canvas.mjs").is_file():
        canvas_mjs = (liuli_web_dir / "canvas.mjs").read_text(encoding="utf-8")
        (dst_ast / "liuli-web.mjs").write_text(canvas_mjs, encoding="utf-8", newline="\n")
        wrapped_js = (
            "// Auto-packaged from host/web/canvas.mjs for offline file:// + HTTP use.\n"
            "(function () {\n"
            '"use strict";\n'
            + canvas_mjs.replace("export async function mount(", "async function mount(")
            + "\nwindow.LiuliWeb = { mount: mount };\n"
            "})();\n"
        )
        (dst_ast / "liuli-web.js").write_text(wrapped_js, encoding="utf-8", newline="\n")

    copied_hw: set[str] = set()
    headings_by_md: dict[Path, list[tuple[int, str, str]]] = {}
    search_items: list[dict[str, str]] = []
    rendered_map: dict[str, RenderedPage] = {}

    for entry in nav:
        src = MANUAL_DIR / entry.rel_md
        md_text = src.read_text(encoding="utf-8")
        page = render_markdown(md_text, src, copied_hw)
        rendered_map[entry.rel_md] = page
        slugger = UniqueSlugs()
        all_h: list[tuple[int, str, str]] = []
        in_f = False
        for raw_ln in md_text.splitlines():
            s = raw_ln.strip()
            if s.startswith("```") or s.startswith("~~~"):
                in_f = not in_f
                continue
            if not in_f:
                hm = re.match(r"^(#{1,6})\s+(.+?)\s*$", s)
                if hm:
                    all_h.append((len(hm.group(1)), slugger.make(hm.group(2)), hm.group(2)))
        headings_by_md[src.resolve()] = all_h

    for idx_pos, entry in enumerate(nav):
        out_html = SITE_DIR / Path(entry.rel_md).with_suffix(".html")
        out_html.parent.mkdir(parents=True, exist_ok=True)
        rel_root = os.path.relpath(SITE_DIR, out_html.parent).replace("\\", "/")
        prefix = "" if rel_root == "." else rel_root + "/"

        sidebar_html = build_sidebar_html(nav, entry.rel_md, prefix)
        page = rendered_map[entry.rel_md]
        toc_links = "".join(
            f'<a class="toc-l{lvl}" href="#{html.escape(slug, quote=True)}">{html.escape(lbl)}</a>'
            for lvl, slug, lbl in page.toc
        )
        toc_aside = (
            f'<aside class="toc"><div class="toc-title">本页速查</div>{toc_links}'
            f'<span class="toc-top" onclick="window.scrollTo({{top:0,behavior:\'smooth\'}})">↑ 回到顶部</span></aside>'
            if page.toc
            else '<aside class="toc"></aside>'
        )

        prev_html = "<div></div>"
        next_html = "<div></div>"
        if idx_pos > 0:
            p_it = nav[idx_pos - 1]
            p_href = prefix + Path(p_it.rel_md).with_suffix(".html").as_posix()
            prev_html = f'<a data-dir="prev" href="{html.escape(p_href, quote=True)}"><small>← 上一篇</small><div>{html.escape(p_it.title)}</div></a>'
        if idx_pos + 1 < len(nav):
            n_it = nav[idx_pos + 1]
            n_href = prefix + Path(n_it.rel_md).with_suffix(".html").as_posix()
            next_html = f'<a data-dir="next" style="text-align:right" href="{html.escape(n_href, quote=True)}"><small>下一篇 →</small><div>{html.escape(n_it.title)}</div></a>'

        crumb = entry.section + (f" / {entry.subgroup}" if entry.subgroup else "") + f" / {entry.title}"
        full_html = f"""<!doctype html>
<html lang="zh-CN" data-theme="dark" data-root="{html.escape(prefix, quote=True)}">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{html.escape(entry.title)} · 琉璃 liuli 1.0.0</title>
  <link rel="icon" type="image/svg+xml" href="{prefix}assets/logo.svg" />
  <link rel="stylesheet" href="{prefix}style.css" />
</head>
<body>
  <div id="scrollProgress" class="scroll-progress"></div>
  <header class="topbar">
    <div class="brand">
      <button class="btn-ui menu-btn" type="button" onclick="toggleSidebar()">目录</button>
      <a href="{prefix}index.html" style="display:flex;align-items:center;gap:9px;color:inherit;text-decoration:none">
        <img src="{prefix}assets/logo.svg" alt="琉璃 logo" />
        <span>琉璃 liuli</span>
      </a>
      <span class="brand-badge">v1.0.0</span>
    </div>
    <div class="top-actions">
      <button class="btn-ui" type="button" onclick="openSearch()">搜索 <kbd>⌘K</kbd></button>
      <button class="btn-ui" type="button" onclick="toggleWideMode(this)" title="切换宽屏代码视角">宽屏</button>
      <button class="btn-ui" type="button" onclick="toggleFontComfort(this)" title="放大正文字号">字号</button>
      <button class="btn-ui" type="button" onclick="toggleDocTheme()">明暗</button>
    </div>
  </header>
  <div class="shell">
    <nav id="sidebar" class="sidebar">{sidebar_html}</nav>
    <script>(function(){{var s=document.getElementById('sidebar');if(!s)return;try{{var m=JSON.parse(sessionStorage.getItem('liuli_nav_subs')||'{{}}');s.querySelectorAll('details[data-sub-id]').forEach(function(d){{var k=d.getAttribute('data-sub-id');if(d.querySelector('.nav-link.active'))d.open=true;else if(k in m)d.open=!!m[k];}});var y=sessionStorage.getItem('liuli_sidebar_scroll');if(y!==null)s.scrollTop=parseInt(y,10)||0;}}catch(_){{}}}})();</script>
    <main class="main">
      <div class="eyebrow">{html.escape(crumb)}</div>
      {page.html_body}
      <div class="pager">{prev_html}{next_html}</div>
    </main>
    {toc_aside}
  </div>
  <div id="searchBackdrop" class="search-backdrop">
    <div class="search-modal">
      <input id="searchInput" type="search" placeholder="输入控件名、特性、Error 或 HAL 驱动 (↑↓ 选择 · Enter 跳转)..." autocomplete="off" />
      <div id="searchResults" class="search-results"></div>
    </div>
  </div>
  <script src="{prefix}search-index.js"></script>
  <script src="{prefix}app.js"></script>
  <script src="{prefix}assets/liuli-web.js"></script>
  <script src="{prefix}assets/liuli-wasm.js"></script>
  <script src="{prefix}demos.js"></script>
</body>
</html>
"""
        out_html.write_text(full_html, encoding="utf-8", newline="\n")
        search_items.append({
            "url": Path(entry.rel_md).with_suffix(".html").as_posix(),
            "section": entry.section + (f" · {entry.subgroup}" if entry.subgroup else ""),
            "title": entry.title,
            "headings": " ".join(lbl for _, _, lbl in page.toc),
            "text": page.plain_text[:2200],
        })

    src_hw_dir = ROOT / "docs" / "hardware"
    dst_hw_dir = SITE_DIR / "assets" / "hardware"
    if src_hw_dir.is_dir():
        dst_hw_dir.mkdir(parents=True, exist_ok=True)
        for src_asset in sorted(src_hw_dir.rglob("*")):
            if src_asset.is_file() and src_asset.suffix.lower() in {".png", ".gif", ".jpg", ".jpeg", ".svg", ".webp"}:
                rel_hw = src_asset.relative_to(src_hw_dir)
                dst_asset = dst_hw_dir / rel_hw
                dst_asset.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src_asset, dst_asset)

    (SITE_DIR / "search-index.js").write_text(
        "window.LIULI_DOC_INDEX = " + json.dumps(search_items, ensure_ascii=False) + ";\n",
        encoding="utf-8",
        newline="\n",
    )
    return headings_by_md


EXPECTED_WIDGET_H2 = ["视觉表现", "交互方式", "接入示例", "接口速查"]
EXPECTED_FEATURE_H2 = ["工作原理", "典型用法", "配置速查"]


def _check_prose_purity(rel_md: str, raw_txt: str, errors: list[str]) -> None:
    """Enforce zero backticks or '::' path noise in headings, leads, bentos, and narrative H2 sections."""
    lines = raw_txt.splitlines()
    in_fence = False
    in_svg = False
    cur_h2 = ""
    cur_dir = ""
    prose_h2 = {"工作原理", "视觉表现", "交互方式"}

    for lineno, line in enumerate(lines, 1):
        s = line.strip()
        if s.startswith("```") or s.startswith("~~~"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if "<svg" in s:
            if "</svg>" not in s:
                in_svg = True
            continue
        if in_svg:
            if "</svg>" in s:
                in_svg = False
            continue

        hm = re.match(r"^(#{1,6})\s+(.+?)\s*$", s)
        if hm:
            lvl = len(hm.group(1))
            htxt = hm.group(2)
            if lvl == 2:
                cur_h2 = htxt
            if "`" in htxt or "::" in htxt:
                errors.append(f"{rel_md}:{lineno}: heading contains code token/path ('{htxt}')")
            continue

        if s.startswith(":::") and s != ":::":
            cur_dir = s[3:].strip().split()[0]
            continue
        if s == ":::":
            cur_dir = ""
            continue

        in_lead_or_bento = cur_dir in {"lead", "bento"}
        in_narrative_h2 = cur_h2 in prose_h2
        if (in_lead_or_bento or in_narrative_h2) and ("`" in line or "::" in line):
            errors.append(f"{rel_md}:{lineno}: prose-vs-code violation in {cur_dir or cur_h2}: {s[:72]}")


def run_checks(nav: list[NavEntry], headings_by_md: dict[Path, list[tuple[int, str, str]]]) -> list[str]:
    errors: list[str] = []

    # 1. SUMMARY coverage
    actual_mds = {p.relative_to(MANUAL_DIR).as_posix() for p in MANUAL_DIR.rglob("*.md") if p.name != "SUMMARY.md"}
    listed_mds = {e.rel_md for e in nav}
    for missing in sorted(actual_mds - listed_mds):
        errors.append(f"orphan manual page missing from SUMMARY.md: {missing}")
    for extra in sorted(listed_mds - actual_mds):
        errors.append(f"SUMMARY.md points to missing page: {extra}")

    # 2. Ergonomic template consistency & prose purity
    for rel_md in sorted(actual_mds):
        raw_txt = (MANUAL_DIR / rel_md).read_text(encoding="utf-8")
        _check_prose_purity(rel_md, raw_txt, errors)
        h2s: list[str] = []
        in_f = False
        for ln in raw_txt.splitlines():
            s = ln.strip()
            if s.startswith("```") or s.startswith("~~~"):
                in_f = not in_f
                continue
            if not in_f and re.match(r"^##\s+", s):
                h2s.append(s[3:].strip())
        if rel_md.startswith("widgets/") and rel_md != "widgets/index.md":
            if ":::specs" not in raw_txt:
                errors.append(f"{rel_md}: widget template missing ':::specs'")
            if ":::playground " not in raw_txt:
                errors.append(f"{rel_md}: widget template missing ':::playground'")
            if h2s != EXPECTED_WIDGET_H2:
                errors.append(f"{rel_md}: widget H2 sequence {h2s} != expected {EXPECTED_WIDGET_H2}")
        elif rel_md.startswith("features/"):
            if ":::specs" not in raw_txt:
                errors.append(f"{rel_md}: feature template missing ':::specs'")
            if ":::playground " not in raw_txt:
                errors.append(f"{rel_md}: feature template missing ':::playground'")
            if ":::steps" not in raw_txt:
                errors.append(f"{rel_md}: feature template missing ':::steps'")
            if h2s != EXPECTED_FEATURE_H2:
                errors.append(f"{rel_md}: feature H2 sequence {h2s} != expected {EXPECTED_FEATURE_H2}")

    # 3. Markdown link, image & anchor check
    for rel_md in sorted(actual_mds):
        src_md = MANUAL_DIR / rel_md
        lines = src_md.read_text(encoding="utf-8").splitlines()
        in_fence = False
        for lineno, line in enumerate(lines, 1):
            s = line.strip()
            if s.startswith("```") or s.startswith("~~~"):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            clean_line = re.sub(r"(`+)([^`]+?)\1", "", line)
            targets = [m.group(1).strip() for m in re.finditer(r"!?\[[^\]]*\]\(([^)]+)\)", clean_line)]
            targets += [m.group(1).strip() for m in re.finditer(r'<img\b[^>]*\bsrc="([^"]+)"', clean_line)]
            for tgt in targets:
                if re.match(r"^[a-zA-Z]+://", tgt) or tgt.startswith("mailto:"):
                    continue
                path_part, _, frag = tgt.partition("#")
                target_file = src_md.resolve() if not path_part else (src_md.parent / path_part).resolve()
                if not target_file.exists():
                    errors.append(f"{rel_md}:{lineno}: broken relative target '{tgt}'")
                    continue
                if frag and target_file in headings_by_md:
                    known = {slug for _, slug, _ in headings_by_md[target_file]}
                    if frag not in known:
                        errors.append(f"{rel_md}:{lineno}: missing anchor '#{frag}' in {path_part or rel_md}")

    for extra_md in sorted([
        ROOT / "README.md",
        *(ROOT / "docs").glob("*.md"),
        *(ROOT / "docs" / "hardware").glob("*.md"),
        *(ROOT / "tools").rglob("*.md"),
    ]):
        if not extra_md.is_file():
            continue
        rel_extra = str(extra_md.relative_to(ROOT))
        in_fence = False
        for lineno, line in enumerate(extra_md.read_text(encoding="utf-8").splitlines(), 1):
            s = line.strip()
            if s.startswith("```") or s.startswith("~~~"):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            clean_line = re.sub(r"(`+)([^`]+?)\1", "", line)
            targets = [m.group(1).strip() for m in re.finditer(r"!?\[[^\]]*\]\(([^)]+)\)", clean_line)]
            targets += [m.group(1).strip() for m in re.finditer(r'<img\b[^>]*\bsrc="([^"]+)"', clean_line)]
            for tgt in targets:
                if re.match(r"^[a-zA-Z]+://", tgt) or tgt.startswith("mailto:"):
                    continue
                path_part, _, frag = tgt.partition("#")
                target_file = extra_md.resolve() if not path_part else (extra_md.parent / path_part).resolve()
                if not target_file.exists():
                    errors.append(f"{rel_extra}:{lineno}: broken relative target '{tgt}'")

    # 4. Generated HTML broken ref, leaked directives, valid playgrounds, zero <select>, JS asset paths
    demos_js = DEMOS_SRC.read_text(encoding="utf-8") if DEMOS_SRC.is_file() else ""
    if re.search(r"<select\b", demos_js, flags=re.IGNORECASE):
        errors.append("apps/manual-demo/browser.js: contains forbidden native '<select>' element")
    if "LiuliWeb.mount" not in demos_js:
        errors.append("apps/manual-demo/browser.js: must mount interactive demos through LiuliWeb.mount (host/web)")
    wasm_builder = (ROOT / "tools" / "build-wasm-demos.py").read_text(encoding="utf-8")
    for legacy_sym in ("wasm_init", "wasm_pointer", "wasm_present", "wasm_rgba_ptr", "wasm_mono_ptr", "wasm_metrics_ptr"):
        if legacy_sym in demos_js:
            errors.append(f"apps/manual-demo/browser.js: still references removed custom WASM export '{legacy_sym}'")
        if legacy_sym in wasm_builder:
            errors.append(f"tools/build-wasm-demos.py: still defines removed custom WASM export '{legacy_sym}'")
    for req_asset in ("assets/liuli-web.mjs", "assets/liuli-web.js"):
        if not (SITE_DIR / req_asset).is_file():
            errors.append(f"missing bundled host/web asset '{req_asset}'")
    for am in re.finditer(r"""["'](assets/[^"'`$]+)["']""", demos_js):
        asset_ref = am.group(1)
        if not (SITE_DIR / asset_ref).exists():
            errors.append(f"apps/manual-demo/browser.js: missing referenced site asset '{asset_ref}'")

    registered_demos = set(re.findall(r'"([a-z0-9-]+)":\s*mount', demos_js))
    if not SITE_DIR.is_dir():
        errors.append("docs/site directory missing")
    else:
        for html_file in SITE_DIR.rglob("*.html"):
            txt = html_file.read_text(encoding="utf-8")
            rel_h = html_file.relative_to(ROOT)
            if re.search(r"<select\b", txt, flags=re.IGNORECASE):
                errors.append(f"{rel_h}: contains forbidden native '<select>' element")
            for leak in (":::", "@tab ", "@item ", "@card "):
                if re.search(rf"<p>.*{re.escape(leak.strip())}", txt):
                    errors.append(f"{rel_h}: unrendered directive marker '{leak.strip()}'")
            for pg_id in re.findall(r'data-playground="([^"]+)"', txt):
                if pg_id not in registered_demos:
                    errors.append(f"{rel_h}: unknown playground ID '{pg_id}' not in apps/manual-demo/browser.js")
            for m in re.finditer(r'\b(?:href|src)="([^"]+)"', txt):
                ref = m.group(1)
                if re.match(r"^[a-zA-Z]+://", ref) or ref.startswith("#"):
                    continue
                path_part = ref.split("#", 1)[0]
                if not path_part:
                    continue
                resolved = (html_file.parent / path_part).resolve()
                if not resolved.exists():
                    errors.append(f"{rel_h}: broken generated ref '{ref}'")

    # 5. Exported Widget & Driver API anti-rot check & renamed workspace path check
    pkg_dirs = workspace_pkg_dirs(ROOT)
    for md_doc in [
        ROOT / "README.md",
        *MANUAL_DIR.rglob("*.md"),
        *(ROOT / "docs").glob("*.md"),
        *(ROOT / "docs" / "hardware").glob("*.md"),
        *(ROOT / "tools").rglob("*.md"),
    ]:
        if md_doc.is_file():
            doc_txt = md_doc.read_text(encoding="utf-8")
            if re.search(r"\b(?:crates|apps|host)/liuli-|tools/liuli-fontpack\b", doc_txt):
                errors.append(f"{md_doc.relative_to(ROOT)}: contains stale pre-rename liuli-* directory path")
    all_manual_corpus = "\n".join(p.read_text(encoding="utf-8") for p in MANUAL_DIR.rglob("*.md"))
    widgets_lib = (pkg_dirs["liuli-widgets"] / "src" / "lib.rs").read_text(encoding="utf-8")
    exported_syms: set[str] = set()
    for block in re.findall(r"pub use [A-Za-z0-9_]+::\{([^}]+)\};", widgets_lib, flags=re.DOTALL):
        for sym in block.split(","):
            s = sym.strip()
            if s:
                exported_syms.add(s)
    key_bsp = [
        "DisplaySink", "ByteWindowSink", "EgDisplaySink", "RotatedDisplaySink",
        "DmaCoordinator", "DmaSink", "AlignedBand", "DmaCacheOps", "TeGate",
        "St7789", "Ili9341", "Ili9488", "Gc9a01", "Rm67162",
        "Ssd1306", "Sh1106", "St7565", "Ssd1680", "MonoFrame",
        "Gt911Decoder", "Ft3168Decoder", "Cst816Decoder", "Xpt2046Calibrator",
        "InputSpec", "InputProfile", "SingleButton", "SingleButtonConfig", "RotaryDetent",
    ]
    skip_subtokens = {
        "ColorScheme", "ElevationScale", "GlassStyle", "InteractionStyle", "Motion",
        "EffectsConfig", "PartRule", "Style", "Typography", "Contrast",
    }
    for sym in sorted((exported_syms | set(key_bsp)) - skip_subtokens):
        if sym not in all_manual_corpus:
            errors.append(f"undocumented exported API symbol in docs/manual/: {sym}")

    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Build and validate templates, links, playgrounds, and API exports")
    args = parser.parse_args()

    if not SUMMARY_PATH.is_file():
        print(f"error: missing {SUMMARY_PATH}", file=sys.stderr)
        return 1

    nav = parse_summary(SUMMARY_PATH)
    headings_by_md = build_site(nav)
    print(f"Built {len(nav)} manual pages -> {SITE_DIR.relative_to(ROOT)}")

    if args.check:
        issues = run_checks(nav, headings_by_md)
        if issues:
            for msg in issues:
                print(f"doc-check error: {msg}", file=sys.stderr)
            return 1
        print(f"doc-check passed: {len(nav)} pages, ergonomic templates OK, zero broken links/playgrounds, 100% API coverage")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
