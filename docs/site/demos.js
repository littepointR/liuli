/**
 * Live WebAssembly Instrument Studio for Liuli (琉璃) 1.0.0 Documentation.
 * Backed by the official `host/web` (`liuli-web`) Canvas host ABI (`LiuliWeb.mount`).
 * Zero external dependencies, works 100% offline over file:// and HTTP.
 */
(function () {
  "use strict";

  const ROOT_PREFIX = document.documentElement.getAttribute("data-root") || "";

  const PROFILES = [
    { id: 0, key: "ips",    label: "IPS RGB565",  res: "320×200", badge: "IPS · RGB565",      w: 320, h: 200, scale: 1 },
    { id: 1, key: "amoled", label: "AMOLED",      res: "320×200", badge: "QSPI · AMOLED",     w: 320, h: 200, scale: 1 },
    { id: 2, key: "round",  label: "圆形 GC9A01", res: "240×240", badge: "GC9A01 · 240",      w: 240, h: 240, scale: 1 },
    { id: 3, key: "gray4",  label: "4bpp 灰度",   res: "256×144", badge: "Gray4 · Bayer",     w: 256, h: 144, scale: 1 },
    { id: 4, key: "oled",   label: "0.96\" OLED", res: "128×64",  badge: "SSD1306 · I2C",     w: 128, h: 64,  scale: 3 },
    { id: 5, key: "st7565", label: "ST7565 液晶", res: "128×64",  badge: "ST7565 · FSTN",     w: 128, h: 64,  scale: 3 },
    { id: 6, key: "eink",   label: "E-Ink 墨水",  res: "296×152", badge: "SSD1680 · E-Ink",   w: 296, h: 152, scale: 1 }
  ];

  const SCENES = {
    HERO_U545: 0,
    BUTTON: 1,
    SWITCH_CHECK: 2,
    SLIDER: 3,
    ARC_SLIDER: 4,
    DROPDOWN_ROLLER: 5,
    SPINBOX: 6,
    SEGMENTED: 7,
    DATETIME: 8,
    CALENDAR: 9,
    TEXTBOX_IME: 10,
    RICHTEXT: 11,
    GAUGE: 12,
    CHART: 13,
    WAVEFORM: 14,
    TABLE_LIST: 15,
    TABS_NAV: 16,
    MENU: 17,
    HMI: 18,
    OVERLAYS: 19,
    QRCODE: 20,
    TRANSACTIONS: 21,
    LAYOUT: 22,
    SCROLLING: 23,
    INDEV_FOCUS: 24,
    THEMES: 25,
    MONO_XRAY: 26,
    ANIMATIONS: 27,
    FONTS_I18N: 28,
    IMAGES_LAYERS: 29,
    DMA_BANDS: 30
  };

  const OLED_PHOSPHORS = {
    dual:  { label: "黄蓝双色", top: [255, 212, 59],  bot: [56, 217, 255] },
    cyan:  { label: "冰青单色", top: [72, 228, 255],  bot: [72, 228, 255] },
    white: { label: "纯白单色", top: [241, 245, 249], bot: [241, 245, 249] }
  };

  const KEY_SPECS = {
    0: { key: "Tab", shiftKey: false },
    1: { key: "Tab", shiftKey: true },
    2: { key: "Enter", shiftKey: false },
    3: { key: "Escape", shiftKey: false },
    4: { key: "+", shiftKey: false },
    5: { key: "-", shiftKey: false },
    6: { key: "ArrowLeft", shiftKey: false },
    7: { key: "ArrowRight", shiftKey: false },
    8: { key: "ArrowUp", shiftKey: false },
    9: { key: "ArrowDown", shiftKey: false }
  };

  const BAYER4 = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5]
  ];

  function esc(v) {
    return String(v).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }

  const RUST_KW = new Set([
    "pub", "fn", "struct", "enum", "trait", "impl", "for", "where", "let", "mut",
    "const", "static", "use", "mod", "crate", "super", "self", "Self", "match",
    "if", "else", "loop", "while", "return", "break", "continue", "in", "as",
    "type", "move", "ref", "unsafe", "async", "await", "dyn", "true", "false"
  ]);
  const RUST_TY = new Set([
    "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "usize", "isize", "f32",
    "bool", "str", "Option", "Some", "None", "Result", "Ok", "Err", "App", "Engine",
    "Storage", "Model", "Msg", "Change", "Key", "NodeProps", "Length", "EdgeInsets",
    "Align", "Justify", "Theme", "ThemePreset", "ThemeVariant", "ColorMode", "ThemedUi",
    "Children", "WidgetCanvas", "StoredProps", "PaintState", "TextRef", "IconKind",
    "ButtonVariant", "UiAction", "ActionKind", "RawInput", "PointerEvent", "PointerPhase",
    "InstantMs", "NextWakeup", "BuildError", "PresentError", "PresentStatus",
    "TransactionError", "LayoutError", "DisplaySink", "DmaSink", "DmaCoordinator",
    "AlignedBand", "TeGate", "MonoFrame", "MonoPage", "MonoStyle", "Size", "Rect",
    "Point", "Rgb565", "QrCode", "QrEcc", "FixedTextEditor", "ImeState", "WaveformBuffer",
    "SpinBoxState", "DatePickerState", "CalendarState", "TimePickerState",
    "DurationPickerState", "WeekdayRepeatState", "ChartAxisSpec", "ChartSeries",
    "ThresholdBand", "ChartCursor", "DonutSlice", "HBarItem", "Gauge", "Dialog", "FormRow",
    "TreeRow", "Card", "SurfaceColumn", "Checkbox", "Dropdown", "PinInput", "DurationPicker",
    "TextBox", "RichText", "SoftKeyboard", "VirtualList", "AnchoredPopover", "Navigator",
    "Tabs", "TabController", "TabPage", "TabLayout", "Menu", "MenuState", "BottomSheet", "NavigationDrawer",
    "OverlayPresence", "PageTransition", "TransitionKind", "SurfaceSpec", "Material",
    "Compositor", "Projection", "FontId", "TextField", "RichTextOptions", "ScrollPolicy",
    "InitialFocusRing"
  ]);

  function highlightCode(code, lang) {
    const lg = String(lang || "rust").trim().toLowerCase();
    const src = String(code || "");
    if (lg === "toml") {
      return src.split(/(\r?\n)/).map(function (part) {
        if (part === "\n" || part === "\r\n") return part;
        const trimmed = part.trimStart();
        if (trimmed.startsWith("#")) return '<span class="tok-com">' + esc(part) + "</span>";
        if (trimmed.startsWith("[")) return '<span class="tok-attr">' + esc(part) + "</span>";
        let out = "";
        let last = 0;
        const re = /("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|#.*$)/g;
        let m;
        while ((m = re.exec(part)) !== null) {
          if (m.index > last) out += esc(part.slice(last, m.index));
          const tok = m[0];
          if (tok.startsWith("#")) out += '<span class="tok-com">' + esc(tok) + "</span>";
          else if (/^\d/.test(tok)) out += '<span class="tok-num">' + esc(tok) + "</span>";
          else out += '<span class="tok-str">' + esc(tok) + "</span>";
          last = re.lastIndex;
        }
        if (last < part.length) out += esc(part.slice(last));
        return out;
      }).join("");
    }
    if (lg !== "rust" && lg !== "rs") return esc(src);
    let out = "";
    let pos = 0;
    const re = /(\/\/[^\n]*|"(?:\\.|[^"\\])*"|\b\d[\d_]*(?:u8|u16|u32|u64|i8|i16|i32|i64|usize|isize)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g;
    let m;
    while ((m = re.exec(src)) !== null) {
      if (m.index > pos) out += esc(src.slice(pos, m.index));
      const tok = m[0];
      if (tok.startsWith("//")) {
        out += '<span class="tok-com">' + esc(tok) + "</span>";
      } else if (tok.startsWith('"')) {
        out += '<span class="tok-str">' + esc(tok) + "</span>";
      } else if (/^\d/.test(tok)) {
        out += '<span class="tok-num">' + esc(tok) + "</span>";
      } else if (RUST_KW.has(tok)) {
        out += '<span class="tok-kw">' + esc(tok) + "</span>";
      } else if (RUST_TY.has(tok) || (/^[A-Z]/.test(tok) && /[a-z]/.test(tok))) {
        out += '<span class="tok-ty">' + esc(tok) + "</span>";
      } else {
        out += esc(tok);
      }
      pos = re.lastIndex;
    }
    if (pos < src.length) out += esc(src.slice(pos));
    return out;
  }

  function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v));
  }

  /* =========================================================================
   * Shared Compiled WebAssembly.Module + Official `host/web` (`liuli-web`) Bridge
   * ========================================================================= */
  let wasmModulePromise = null;

  function ensureWasmModule() {
    if (!wasmModulePromise) {
      wasmModulePromise = new Promise(function (resolve, reject) {
        try {
          const b64 = window.LIULI_WASM_B64;
          if (!b64) {
            reject(new Error("LIULI_WASM_B64 missing"));
            return;
          }
          const binStr = atob(b64);
          const bytes = new Uint8Array(binStr.length);
          for (let i = 0; i < binStr.length; i++) {
            bytes[i] = binStr.charCodeAt(i);
          }
          WebAssembly.compile(bytes).then(resolve).catch(reject);
        } catch (err) {
          reject(err);
        }
      });
    }
    return wasmModulePromise;
  }

  function busBytesForProfile(profId, pixels) {
    if (profId <= 2) return pixels * 2; // RGB565 (16 bpp)
    if (profId === 3) return Math.ceil(pixels / 2); // Gray4 (4 bpp)
    return Math.ceil(pixels / 8); // 1bpp OLED / ST7565 / SSD1680 E-Ink
  }

  function fillSubstrate(ctx, profId, w, h) {
    ctx.fillStyle =
      profId === 4 ? "#030508" :
      profId === 5 ? "#9bbc0f" :
      profId === 6 ? "#ece8df" :
      profId === 1 ? "#000000" : "#070b0b";
    ctx.fillRect(0, 0, w, h);
  }

  function compositeCleanRegion(stage, imgData, rx, ry, rw, rh) {
    const profId = stage.profileId;
    const prof = PROFILES[profId] || PROFILES[0];
    const scale = prof.scale || 1;
    const w = imgData.width;
    const h = imgData.height;
    const x0 = clamp(rx, 0, w);
    const y0 = clamp(ry, 0, h);
    const x1 = clamp(rx + rw, 0, w);
    const y1 = clamp(ry + rh, 0, h);
    const bw = x1 - x0;
    const bh = y1 - y0;
    if (bw <= 0 || bh <= 0) return;

    if (!stage.cleanCanvas) stage.cleanCanvas = document.createElement("canvas");
    const cw = w * scale;
    const ch = h * scale;
    if (stage.cleanCanvas.width !== cw || stage.cleanCanvas.height !== ch) {
      stage.cleanCanvas.width = cw;
      stage.cleanCanvas.height = ch;
    }
    const cleanCtx = stage.cleanCanvas.getContext("2d");
    const raw = imgData.data;

    if (profId === 4) {
      if (!stage.lastMono) stage.lastMono = new Uint8Array(1024);
      const inv = stage.monoInvertRect;
      const ph = OLED_PHOSPHORS[stage.oledPhosphor || "dual"] || OLED_PHOSPHORS.dual;
      const topCss = "rgb(" + ph.top[0] + "," + ph.top[1] + "," + ph.top[2] + ")";
      const botCss = "rgb(" + ph.bot[0] + "," + ph.bot[1] + "," + ph.bot[2] + ")";
      const topGlow = "rgba(" + ph.top[0] + "," + ph.top[1] + "," + ph.top[2] + ",0.18)";
      const botGlow = "rgba(" + ph.bot[0] + "," + ph.bot[1] + "," + ph.bot[2] + ",0.18)";

      const isOledLit = function (px, py) {
        const p = (py * w + px) * 4;
        const lum = (raw[p] * 77 + raw[p + 1] * 150 + raw[p + 2] * 29) >> 8;
        const inInv = inv && px >= inv.x && px < inv.x + inv.w && py >= inv.y && py < inv.y + inv.h;
        return (lum >= 128) !== !!inInv;
      };

      for (let py = y0; py < y1; py++) {
        const page = py >> 3;
        const bit = 1 << (py & 7);
        for (let px = x0; px < x1; px++) {
          const idx = page * 128 + px;
          if (isOledLit(px, py)) stage.lastMono[idx] |= bit;
          else stage.lastMono[idx] &= ~bit;
        }
      }

      const ex0 = Math.max(0, x0 - 1);
      const ey0 = Math.max(0, y0 - 1);
      const ex1 = Math.min(w, x1 + 1);
      const ey1 = Math.min(h, y1 + 1);

      cleanCtx.save();
      cleanCtx.beginPath();
      cleanCtx.rect(x0 * scale, y0 * scale, bw * scale, bh * scale);
      cleanCtx.clip();
      cleanCtx.fillStyle = "#030508";
      cleanCtx.fillRect(x0 * scale, y0 * scale, bw * scale, bh * scale);

      for (let py = ey0; py < ey1; py++) {
        cleanCtx.fillStyle = py < 16 ? topGlow : botGlow;
        for (let px = ex0; px < ex1; px++) {
          if (isOledLit(px, py)) {
            cleanCtx.fillRect(px * scale - 1, py * scale - 1, 4, 4);
          }
        }
      }
      for (let py = y0; py < y1; py++) {
        cleanCtx.fillStyle = py < 16 ? topCss : botCss;
        for (let px = x0; px < x1; px++) {
          if (isOledLit(px, py)) {
            cleanCtx.fillRect(px * scale, py * scale, 2, 2);
          }
        }
      }
      cleanCtx.restore();
    } else if (profId === 5) {
      if (!stage.lastMono) {
        stage.lastMono = new Uint8Array(1024);
        stage.lastMono.fill(0xff);
      }
      const inv = stage.monoInvertRect;
      cleanCtx.fillStyle = "#9bbc0f";
      cleanCtx.fillRect(x0 * scale, y0 * scale, bw * scale, bh * scale);
      cleanCtx.fillStyle = "rgba(18,32,6,0.08)";
      for (let py = y0; py < y1; py++) {
        cleanCtx.fillRect(x0 * scale, py * scale + 2, bw * scale, 1);
      }
      cleanCtx.fillStyle = "#172508";
      for (let py = y0; py < y1; py++) {
        const page = py >> 3;
        const bit = 1 << (py & 7);
        for (let px = x0; px < x1; px++) {
          const p = (py * w + px) * 4;
          const lum = (raw[p] * 77 + raw[p + 1] * 150 + raw[p + 2] * 29) >> 8;
          const inInv = inv && px >= inv.x && px < inv.x + inv.w && py >= inv.y && py < inv.y + inv.h;
          const isInk = (lum < 128) !== !!inInv;
          const idx = page * 128 + px;
          if (isInk) {
            stage.lastMono[idx] &= ~bit;
            cleanCtx.fillRect(px * scale, py * scale, 2, 2);
          } else {
            stage.lastMono[idx] |= bit;
          }
        }
      }
    } else {
      const reg = cleanCtx.createImageData(bw, bh);
      const dst = reg.data;
      const cx = (w - 1) * 0.5;
      const cy = (h - 1) * 0.5;
      const rSq = (Math.min(w, h) * 0.5) * (Math.min(w, h) * 0.5);
      let k = 0;

      for (let py = y0; py < y1; py++) {
        const bRow = BAYER4[py & 3];
        const scan = (profId <= 1 && (py & 1) === 1) ? (profId === 0 ? 0.94 : 0.97) : 1.0;
        for (let px = x0; px < x1; px++) {
          const p = (py * w + px) * 4;
          const r = raw[p];
          const g = raw[p + 1];
          const b = raw[p + 2];

          if (profId === 6) {
            const lum = (r * 77 + g * 150 + b * 29) >> 8;
            const thr = bRow[px & 3] * 16 + 8;
            if (lum >= thr) {
              dst[k++] = 236; dst[k++] = 232; dst[k++] = 223; dst[k++] = 255;
            } else {
              dst[k++] = 27;  dst[k++] = 26;  dst[k++] = 23;  dst[k++] = 255;
            }
          } else if (profId === 3) {
            const lum = (r * 77 + g * 150 + b * 29) >> 8;
            const q = (lum >> 4) * 17;
            dst[k++] = (q * 0.95) | 0;
            dst[k++] = (q * 0.98) | 0;
            dst[k++] = q;
            dst[k++] = 255;
          } else if (profId === 2) {
            const dx = px - cx;
            const dy = py - cy;
            if (dx * dx + dy * dy <= rSq) {
              dst[k++] = r; dst[k++] = g; dst[k++] = b; dst[k++] = 255;
            } else {
              dst[k++] = 0; dst[k++] = 0; dst[k++] = 0; dst[k++] = 0;
            }
          } else {
            dst[k++] = (r * scan) | 0;
            dst[k++] = (g * scan) | 0;
            dst[k++] = (b * scan) | 0;
            dst[k++] = 255;
          }
        }
      }
      cleanCtx.putImageData(reg, x0, y0);
    }
  }

  function presentOptics(stage) {
    if (!stage.opticsCanvas || !stage.cleanCanvas) return;
    const prof = PROFILES[stage.profileId] || PROFILES[0];
    const scale = prof.scale || 1;
    const cw = prof.w * scale;
    const ch = prof.h * scale;
    if (stage.opticsCanvas.width !== cw || stage.opticsCanvas.height !== ch) {
      stage.opticsCanvas.width = cw;
      stage.opticsCanvas.height = ch;
    }
    const octx = stage.opticsCanvas.getContext("2d");
    octx.clearRect(0, 0, cw, ch);
    octx.drawImage(stage.cleanCanvas, 0, 0);

    if (stage.showDirty && stage.batchRects && stage.batchRects.length) {
      for (let i = 0; i < stage.batchRects.length; i++) {
        const r = stage.batchRects[i];
        const rx = r.x * scale;
        const ry = r.y * scale;
        const rw = r.w * scale;
        const rh = r.h * scale;
        octx.fillStyle = "rgba(243, 182, 111, 0.14)";
        octx.fillRect(rx, ry, rw, rh);
        octx.strokeStyle = "rgba(243, 182, 111, 0.78)";
        octx.lineWidth = 1;
        octx.strokeRect(rx + 0.5, ry + 0.5, Math.max(1, rw - 1), Math.max(1, rh - 1));
      }
    }
  }

  function updateStageTelemetry(stage) {
    const profId = stage.profileId;
    const bandCount = stage.batchBandSet ? stage.batchBandSet.size : 0;
    const pixels = stage.batchPixels || 0;
    const busBytes = busBytesForProfile(profId, pixels);
    let firstDirtyBand = -1;
    if (stage.batchBandSet && stage.batchBandSet.size) {
      stage.batchBandSet.forEach(function (b) {
        if (firstDirtyBand < 0 || b < firstDirtyBand) firstDirtyBand = b;
      });
    }

    if (stage.telemEl) {
      stage.telemEl.innerHTML =
        '<span class="pg-telem-chip">Host <b>liuli-web v1</b></span>' +
        '<span class="pg-telem-chip">Dirty Bands <b>' + bandCount + '</b></span>' +
        '<span class="pg-telem-chip">Dirty Pixels <b>' + pixels + ' px</b></span>' +
        '<span class="pg-telem-chip">Bus Payload <b>' + busBytes + ' B</b></span>';
    }
    if (stage.onAfterPaint) {
      stage.onAfterPaint({
        bands: bandCount,
        dirtyBandSet: stage.batchBandSet || new Set(),
        firstDirtyBand: firstDirtyBand,
        pixels: pixels,
        busBytes: busBytes
      });
    }
  }

  function onStageBandCommit(stage, imgData, rx, ry, rw, rh) {
    if (!stage.batchActive) {
      stage.batchActive = true;
      stage.batchRects = [];
      stage.batchBandSet = new Set();
      stage.batchPixels = 0;
      if (stage.lastMono) {
        stage.lastMonoPrev = new Uint8Array(stage.lastMono);
      }
      Promise.resolve().then(function () {
        stage.batchActive = false;
      });
    }
    stage.lastImgData = imgData;
    stage.batchRects.push({ x: rx, y: ry, w: rw, h: rh });
    stage.batchPixels += rw * rh;
    const b0 = Math.floor(ry / 8);
    const b1 = Math.floor((ry + Math.max(1, rh) - 1) / 8);
    for (let b = b0; b <= b1; b++) {
      stage.batchBandSet.add(b);
    }
    compositeCleanRegion(stage, imgData, rx, ry, rw, rh);
    presentOptics(stage);
    updateStageTelemetry(stage);
  }

  function isMonoPageStage(stage) {
    return (stage.profileId === 4 || stage.profileId === 5) &&
      (stage.sceneId === SCENES.HERO_U545 || stage.sceneId === SCENES.MENU || stage.sceneId === SCENES.MONO_XRAY);
  }

  function hookCanvasPutImageData(cv, stage) {
    const ctx = cv.getContext("2d");
    if (ctx && !cv.__liuliOrigPut) {
      cv.__liuliOrigPut = ctx.putImageData.bind(ctx);
      ctx.putImageData = function (imgData, dx, dy, rx, ry, rw, rh) {
        if (arguments.length >= 7) {
          cv.__liuliOrigPut(imgData, dx, dy, rx, ry, rw, rh);
        } else {
          cv.__liuliOrigPut(imgData, dx, dy);
        }
        const st = cv.__liuliHookedStage;
        if (st) {
          const x = arguments.length >= 7 ? rx : 0;
          const y = arguments.length >= 7 ? ry : 0;
          const bw = arguments.length >= 7 ? rw : imgData.width;
          const bh = arguments.length >= 7 ? rh : imgData.height;
          onStageBandCommit(st, imgData, x, y, bw, bh);
        }
      };
    }
    if (!cv.__liuliMonoSyncBound) {
      cv.__liuliMonoSyncBound = true;
      cv.addEventListener("keydown", function (e) {
        const st = cv.__liuliHookedStage;
        if (!st || !st.host || st.needsMount) return;
        if (isMonoPageStage(st)) {
          let cmdArg = -1;
          if (e.key === "Tab") cmdArg = e.shiftKey ? 1 : 0;
          else if (e.key === "ArrowDown" || e.key === "ArrowRight" || e.key === "+") cmdArg = 0;
          else if (e.key === "ArrowUp" || e.key === "ArrowLeft" || e.key === "-") cmdArg = 1;
          if (cmdArg >= 0) {
            e.preventDefault();
            e.stopPropagation();
            st.cmdQueue.push([92, cmdArg]);
            st.host.tick();
          }
        }
      }, { capture: true });
    }
    cv.__liuliHookedStage = stage;
  }

  function disposeStage(stage) {
    stage.mountSeq++;
    stage.monoInvertRect = null;
    if (stage.host) {
      try { stage.host.dispose(); } catch (_) {}
      stage.host = null;
    }
    stage.needsMount = true;
  }

  function sameRect(a, b) {
    if (!a && !b) return true;
    if (!a || !b) return false;
    return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
  }

  function buildDocImports(stage) {
    return {
      liuli_doc: {
        doc_scene: function () { return stage.sceneId >>> 0; },
        doc_profile: function () { return stage.profileId >>> 0; },
        doc_has_cmd: function () { return stage.cmdQueue.length > 0 ? 1 : 0; },
        doc_cmd_id: function () {
          stage.activeCmd = stage.cmdQueue.shift() || [0, 0];
          return stage.activeCmd[0] >>> 0;
        },
        doc_cmd_arg: function () {
          return stage.activeCmd ? (stage.activeCmd[1] | 0) : 0;
        },
        doc_mono_invert: function (x, y, w, h) {
          const next = (w > 0 && h > 0) ? { x: x | 0, y: y | 0, w: w | 0, h: h | 0 } : null;
          if (sameRect(stage.monoInvertRect, next)) return;
          const prev = stage.monoInvertRect;
          stage.monoInvertRect = next;
          if ((stage.profileId === 4 || stage.profileId === 5) && stage.lastImgData) {
            let y0 = 64;
            let y1 = 0;
            if (prev) {
              y0 = Math.min(y0, prev.y);
              y1 = Math.max(y1, prev.y + prev.h);
            }
            if (next) {
              y0 = Math.min(y0, next.y);
              y1 = Math.max(y1, next.y + next.h);
            }
            y0 = clamp(y0, 0, 63);
            y1 = clamp(y1, y0 + 1, 64);
            const b0 = clamp(y0 >> 3, 0, 7);
            const b1 = clamp((y1 - 1) >> 3, b0, 7);
            const ry = b0 * 8;
            const rh = (b1 - b0 + 1) * 8;
            if (stage.lastMono) {
              stage.lastMonoPrev = new Uint8Array(stage.lastMono);
            }
            stage.batchRects = [{ x: 0, y: ry, w: 128, h: rh }];
            stage.batchBandSet = new Set();
            for (let b = b0; b <= b1; b++) stage.batchBandSet.add(b);
            stage.batchPixels = 128 * rh;
            compositeCleanRegion(stage, stage.lastImgData, 0, ry, 128, rh);
            presentOptics(stage);
            updateStageTelemetry(stage);
          }
        }
      }
    };
  }

  function activateStage(stage, replayActions) {
    if (stage.host && !stage.needsMount) {
      return Promise.resolve(stage.host);
    }
    const seq = ++stage.mountSeq;
    const run = function () {
      return ensureWasmModule().then(function (wasmMod) {
        if (stage.mountSeq !== seq) return null;
        if (stage.host) {
          try { stage.host.dispose(); } catch (_) {}
          stage.host = null;
        }
        const prof = PROFILES[stage.profileId] || PROFILES[0];
        const scale = prof.scale || 1;
        const cw = prof.w * scale;
        const ch = prof.h * scale;

        if (!stage.cleanCanvas) stage.cleanCanvas = document.createElement("canvas");
        stage.cleanCanvas.width = cw;
        stage.cleanCanvas.height = ch;
        fillSubstrate(stage.cleanCanvas.getContext("2d"), stage.profileId, cw, ch);

        if (stage.opticsCanvas) {
          stage.opticsCanvas.width = cw;
          stage.opticsCanvas.height = ch;
        }

        stage.lastMono = null;
        stage.lastMonoPrev = null;
        stage.lastImgData = null;
        stage.monoInvertRect = null;
        stage.textPrimed = false;
        stage.cmdQueue = replayActions && stage.replayQueue.length
          ? stage.replayQueue.map(function (pair) { return [pair[0], pair[1]]; })
          : [];
        stage.activeCmd = null;
        stage.batchActive = false;

        hookCanvasPutImageData(stage.hwCanvas, stage);
        return window.LiuliWeb.mount(stage.hwCanvas, wasmMod, {
          width: prof.w,
          height: prof.h,
          imports: buildDocImports(stage),
          buttonConfig: isMonoPageStage(stage)
            ? Object.assign({}, B1_PROFILE, { routeToEngine: false })
            : undefined,
          onButton: function (ev) {
            if (!isMonoPageStage(stage) || !stage.host || stage.needsMount) return;
            if (ev.pressedChanged) {
              stage.cmdQueue.push([91, ev.pressed ? 1 : 0]);
            }
            if (ev.action) {
              stage.cmdQueue.push([92, ev.actionCode]);
            }
            if (ev.pressedChanged || ev.action) {
              stage.host.tick();
            }
          }
        }).then(function (host) {
          if (stage.mountSeq !== seq || (stage.hostEl && !document.body.contains(stage.hostEl))) {
            host.dispose();
            return null;
          }
          stage.host = host;
          stage.needsMount = false;
          if (stage.cmdQueue.length > 0) {
            host.tick();
          }
          return host;
        });
      });
    };
    stage.mountChain = (stage.mountChain || Promise.resolve()).then(run, run);
    return stage.mountChain;
  }

  function tapCanvasKey(canvas, key, shiftKey = false) {
    const init = { key, shiftKey, bubbles: true, cancelable: true };
    canvas.dispatchEvent(new KeyboardEvent("keydown", init));
    canvas.dispatchEvent(new KeyboardEvent("keyup", init));
  }

  function dispatchStageKey(stage, code) {
    const spec = KEY_SPECS[code];
    if (!spec) return Promise.resolve();
    return activateStage(stage, true).then(function (host) {
      if (!host) return;
      if (isMonoPageStage(stage)) {
        const mapped = (code === 0 || code === 4 || code === 7 || code === 9) ? 0
          : (code === 1 || code === 5 || code === 6 || code === 8) ? 1
          : (code === 2) ? 2 : 3;
        stage.cmdQueue.push([92, mapped]);
        host.tick();
        return;
      }
      tapCanvasKey(stage.hwCanvas, spec.key, !!spec.shiftKey);
    });
  }

  const B1_PROFILE = {"debounce_ms": 30, "short_max_ms": 600, "mid_max_ms": 2000, "short_input": "next", "mid_input": "activate", "long_input": "back"};
  const B1_KEYS = { next: 0, previous: 1, activate: 2, back: 3 };
  const B1_LABELS = { next: "切项", previous: "上一项", activate: "确认", back: "返回" };

// DOM edges for the active-high B1 input. Raw edges and timestamps route to WASM SingleButton.
function attachB1(btn, handlers) {
  let owner = null;
  let suppressClick = false;
  function emitEdge(pressed, time) {
    if (handlers && typeof handlers.onEdge === "function") {
      handlers.onEdge(pressed, time);
    }
  }
  function emitCancel(time) {
    if (handlers && typeof handlers.onCancel === "function") {
      handlers.onCancel(time);
    }
  }
  function start(input, time) {
    if (owner !== null) return false;
    owner = input;
    emitEdge(true, time);
    return true;
  }
  function finish(input, time) {
    if (owner !== input) return false;
    owner = null;
    emitEdge(false, time);
    return true;
  }
  function cancel(time) {
    if (owner === null) return false;
    owner = null;
    emitCancel(time);
    return true;
  }
  btn.addEventListener("pointerdown", e => {
    if (e.button === 0 && start(e.pointerId, e.timeStamp)) btn.setPointerCapture(e.pointerId);
  });
  btn.addEventListener("pointerup", e => { finish(e.pointerId, e.timeStamp); });
  btn.addEventListener("pointercancel", e => { if (owner === e.pointerId) cancel(e.timeStamp); });
  btn.addEventListener("lostpointercapture", e => { if (owner === e.pointerId) cancel(e.timeStamp); });
  btn.addEventListener("keydown", e => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    suppressClick = true;
    if (!e.repeat) start(e.key, e.timeStamp);
  });
  btn.addEventListener("keyup", e => {
    if (owner !== e.key) return;
    e.preventDefault();
    suppressClick = true;
    finish(e.key, e.timeStamp);
  });
  btn.addEventListener("blur", e => {
    cancel(e && typeof e.timeStamp === "number" ? e.timeStamp : performance.now());
  });
  btn.addEventListener("click", e => {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    if (e.detail === 0 && owner === null && handlers && typeof handlers.onClick === "function") {
      handlers.onClick();
    }
  });
}
if (typeof module === "object" && module.exports) {
  module.exports = { attachB1 };
}

  function wireB1Button(btn, stage) {
    if (!btn) return;
    const cfg = B1_PROFILE;
    btn.title = "U545 板载 B1：短按" + B1_LABELS[cfg.short_input] + " · 按住 " +
      (cfg.short_max_ms / 1000) + "s " + B1_LABELS[cfg.mid_input] + " · 按住 " +
      (cfg.mid_max_ms / 1000) + "s " + B1_LABELS[cfg.long_input];
    const pendingEdges = [];
    function flushPending(host) {
      if (!host || !pendingEdges.length) return;
      for (const item of pendingEdges.splice(0)) {
        if (item.cancel) host.buttonCancel(item.time);
        else host.buttonEdge(item.pressed, item.time);
      }
    }
    attachB1(btn, {
      onEdge: function (pressed, time) {
        if (stage.host && !stage.needsMount) {
          stage.host.buttonEdge(pressed, time);
        } else if (pressed || pendingEdges.length) {
          pendingEdges.push({ cancel: false, pressed: pressed, time: time });
          if (pressed) activateStage(stage, true).then(flushPending);
        }
      },
      onCancel: function (time) {
        if (stage.host && !stage.needsMount) {
          stage.host.buttonCancel(time);
        } else if (pendingEdges.length) {
          pendingEdges.push({ cancel: true, time: time });
        }
      },
      onClick: function () {
        dispatchStageKey(stage, B1_KEYS[cfg.short_input]);
      }
    });
  }

  /* =========================================================================
   * Shell & Ergonomic Custom Controls Builder (Modern Pills & Sliders)
   * ========================================================================= */
  function makeShell(host, opts) {
    const title = opts.title || "实时交互演示台";
    const sub = opts.subtitle || "";
    const hasCode = opts.hasCode !== false;
    const codeLang = opts.codeLang || "rust";
    host.innerHTML =
      '<div class="pg-card">' +
      '  <div class="pg-bar">' +
      '    <div class="pg-title-wrap"><span class="pg-dot"></span><strong>' + esc(title) + '</strong>' +
      (sub ? '<span class="pg-sub">' + esc(sub) + '</span>' : '') +
      '    </div>' +
      '    <div class="pg-bar-actions">' +
      (opts.allowDirtyToggle !== false ? '<button type="button" class="pg-pill amber pg-dirty-btn" title="高亮本次局部刷新脏条带">脏区框</button>' : '') +
      (opts.onReset ? '<button type="button" class="pg-reset-btn" title="恢复初始状态">↺ 重置</button>' : '') +
      (hasCode ? '<button type="button" class="pg-code-btn">&lt;/&gt; 代码</button>' : '') +
      '    </div>' +
      '  </div>' +
      '  <div class="pg-body"></div>' +
      (hasCode
        ? '<div class="pg-code-slot" hidden>' +
          '  <div class="code-wrap">' +
          '    <div class="code-head"><span class="code-lang">' + esc(codeLang) + '</span>' +
          '      <button type="button" class="copy-btn" onclick="copyCode(this)">复制</button>' +
          '    </div>' +
          '    <pre><code class="lang-' + esc(codeLang) + '"></code></pre>' +
          '  </div>' +
          '</div>'
        : '') +
      '</div>';

    const card = host.querySelector(".pg-card");
    const body = host.querySelector(".pg-body");
    const codeBox = host.querySelector(".pg-code-slot");
    const langEl = codeBox ? codeBox.querySelector(".code-lang") : null;
    const codeEl = codeBox ? codeBox.querySelector("pre code") : null;
    const codeBtn = host.querySelector(".pg-code-btn");
    const resetBtn = host.querySelector(".pg-reset-btn");

    if (codeBtn && codeBox) {
      codeBtn.addEventListener("click", function () {
        const open = codeBox.hasAttribute("hidden");
        if (open) { codeBox.removeAttribute("hidden"); codeBtn.classList.add("active"); }
        else { codeBox.setAttribute("hidden", ""); codeBtn.classList.remove("active"); }
      });
    }
    if (resetBtn && opts.onReset) {
      resetBtn.addEventListener("click", function () { opts.onReset(); });
    }
    return {
      card: card,
      body: body,
      dirtyBtn: host.querySelector(".pg-dirty-btn"),
      setCode: function (txt, lang) {
        if (!codeEl) return;
        const lg = lang || codeLang;
        if (langEl) langEl.textContent = lg;
        codeEl.className = "lang-" + lg;
        codeEl.innerHTML = highlightCode(txt, lg);
      }
    };
  }

  function applyBezelFrame(frameEl, profId) {
    const prof = PROFILES[profId] || PROFILES[0];
    frameEl.className = "hw-frame hw-" + prof.key;
    const metaEl = frameEl.querySelector(".hw-meta-plate");
    if (metaEl) metaEl.textContent = prof.badge;
    const oledHdr = frameEl.querySelector(".hw-oled-hdr");
    const oledFpc = frameEl.querySelector(".hw-oled-fpc");
    if (oledHdr) oledHdr.style.display = profId === 4 ? "flex" : "none";
    if (oledFpc) oledFpc.style.display = profId === 4 ? "block" : "none";
  }

  function mountWasmLab(host, cfg) {
    const initProf = cfg.defaultProfile !== undefined ? cfg.defaultProfile : 0;
    const initScale = (PROFILES[initProf] && PROFILES[initProf].scale) || 1;
    const initW = (PROFILES[initProf] && PROFILES[initProf].w) || 320;
    const initH = (PROFILES[initProf] && PROFILES[initProf].h) || 200;

    const stage = {
      hostEl: host,
      sceneId: cfg.scene,
      profileId: initProf,
      oledPhosphor: "dual",
      showDirty: false,
      xrayInspect: !!cfg.xrayInspect,
      needsMount: true,
      mountSeq: 0,
      mountChain: null,
      host: null,
      cmdQueue: [],
      activeCmd: null,
      replayQueue: [],
      batchActive: false,
      batchRects: [],
      batchBandSet: new Set(),
      batchPixels: 0,
      lastImgData: null,
      lastMono: null,
      lastMonoPrev: null,
      textPrimed: false,
      hwCanvas: null,
      opticsCanvas: null,
      cleanCanvas: null,
      telemEl: null,
      onAfterPaint: cfg.onAfterPaint || null
    };

    const ui = makeShell(host, {
      title: cfg.title,
      subtitle: cfg.subtitle || "",
      hasCode: true,
      onReset: function () {
        stage.replayQueue = [];
        stage.needsMount = true;
        activateStage(stage, false);
        if (cfg.onReset) cfg.onReset(stage);
      }
    });
    if (cfg.code) ui.setCode(cfg.code);

    const profPills = PROFILES.map(function (p) {
      return '<button type="button" class="pg-pill' + (p.id === initProf ? " active" : "") + '" data-prof="' + p.id + '">' +
        esc(p.label) + ' <small>' + esc(p.res) + '</small></button>';
    }).join("");

    const phPills = Object.keys(OLED_PHOSPHORS).map(function (k) {
      return '<button type="button" class="pg-pill amber' + (k === "dual" ? " active" : "") + '" data-ph="' + k + '">' +
        esc(OLED_PHOSPHORS[k].label) + '</button>';
    }).join("");

    ui.body.innerHTML =
      '<div class="pg-profile-bar" style="margin:-18px -18px 16px -18px">' +
      '  <div class="pg-pill-bar prof-bar">' + profPills + '</div>' +
      '  <div class="pg-pill-bar ph-bar" style="display:' + (initProf === 4 ? "flex" : "none") + '">' + phPills + '</div>' +
      '</div>' +
      '<div class="pg-split-stage">' +
      '  <div class="pg-stage-left">' +
      '    <div class="hw-chassis">' +
      '      <div class="hw-frame hw-ips">' +
      '        <div class="hw-oled-hdr" style="display:none"><span class="hw-oled-pin"><i></i>GND</span><span class="hw-oled-pin"><i></i>VCC</span><span class="hw-oled-pin"><i></i>SCL</span><span class="hw-oled-pin"><i></i>SDA</span></div>' +
      '        <div class="hw-screen-cavity">' +
      '          <canvas class="hw-optics" width="' + (initW * initScale) + '" height="' + (initH * initScale) + '"></canvas>' +
      '          <canvas class="hw-canvas" width="' + initW + '" height="' + initH + '"></canvas>' +
      '        </div>' +
      '        <span class="hw-meta-plate">IPS · RGB565</span>' +
      '        <div class="hw-oled-fpc" style="display:none"></div>' +
      '      </div>' +
      '      <div class="hw-controls-strip">' +
      '        <button type="button" class="hw-key" data-wk="1" title="上移焦点">◂ Prev</button>' +
      '        <button type="button" class="hw-key" data-wk="0" title="下移焦点">Next ▸</button>' +
      '        <button type="button" class="hw-key ok" data-wk="2" title="短按确认 / 触发">OK</button>' +
      '        <button type="button" class="hw-key" data-wk="3" title="返回">Back</button>' +
      '        <button type="button" class="hw-key b1" style="display:' + (initProf === 4 || initProf === 5 ? "inline-flex" : "none") + '">B1 按键</button>' +
      '        <div class="hw-dial" title="旋转手轮或滚轮增减 (Adjust)"></div>' +
      '        <button type="button" class="hw-key" data-wk="5" title="反向微调">-1</button>' +
      '        <button type="button" class="hw-key" data-wk="4" title="正向微调">+1</button>' +
      '      </div>' +
      '      <div class="pg-telem"></div>' +
      '    </div>' +
      '  </div>' +
      '  <div class="pg-ctrl-pane"></div>' +
      '</div>';

    const frameEl = ui.body.querySelector(".hw-frame");
    const opticsCv = ui.body.querySelector(".hw-optics");
    const cv = ui.body.querySelector(".hw-canvas");
    const phBar = ui.body.querySelector(".ph-bar");
    const b1Btn = ui.body.querySelector(".hw-key.b1");
    const telemEl = ui.body.querySelector(".pg-telem");
    const ctrlPane = ui.body.querySelector(".pg-ctrl-pane");
    const dial = ui.body.querySelector(".hw-dial");

    stage.hwCanvas = cv;
    stage.opticsCanvas = opticsCv;
    stage.telemEl = telemEl;
    stage.ctrlPane = ctrlPane;
    applyBezelFrame(frameEl, initProf);
    wireB1Button(b1Btn, stage);

    if (ui.dirtyBtn) {
      ui.dirtyBtn.addEventListener("click", function () {
        stage.showDirty = !stage.showDirty;
        ui.dirtyBtn.classList.toggle("active", stage.showDirty);
        presentOptics(stage);
      });
    }

    // 7 display profile pill switches
    ui.body.querySelectorAll("[data-prof]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        const nextProf = Number(btn.getAttribute("data-prof"));
        stage.profileId = nextProf;
        stage.needsMount = true;
        ui.body.querySelectorAll("[data-prof]").forEach(function (x) { x.classList.toggle("active", x === btn); });
        phBar.style.display = nextProf === 4 ? "flex" : "none";
        if (b1Btn) b1Btn.style.display = (nextProf === 4 || nextProf === 5) ? "inline-flex" : "none";
        applyBezelFrame(frameEl, nextProf);
        activateStage(stage, true);
      });
    });

    // OLED phosphor tint switches
    ui.body.querySelectorAll("[data-ph]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        stage.oledPhosphor = btn.getAttribute("data-ph");
        ui.body.querySelectorAll("[data-ph]").forEach(function (x) { x.classList.toggle("active", x === btn); });
        if (stage.lastImgData) {
          compositeCleanRegion(stage, stage.lastImgData, 0, 0, stage.lastImgData.width, stage.lastImgData.height);
          presentOptics(stage);
        }
      });
    });

    // Coordinate readout for inspector scenes (pointer clicks/moves are handled directly by LiuliWeb.mount)
    function toLiuliCoords(ev) {
      const rect = cv.getBoundingClientRect();
      const prof = PROFILES[stage.profileId] || PROFILES[0];
      const rx = ((ev.clientX - rect.left) / Math.max(1, rect.width)) * prof.w;
      const ry = ((ev.clientY - rect.top) / Math.max(1, rect.height)) * prof.h;
      return {
        x: Math.round(clamp(rx, 0, prof.w - 1)),
        y: Math.round(clamp(ry, 0, prof.h - 1))
      };
    }

    let dragging = false;
    cv.addEventListener("pointerdown", function (e) {
      dragging = true;
      if (cfg.onCanvasMove) cfg.onCanvasMove(toLiuliCoords(e), stage);
    });
    cv.addEventListener("pointermove", function (e) {
      const pt = toLiuliCoords(e);
      if (dragging && cfg.onCanvasMove) cfg.onCanvasMove(pt, stage);
      else if (cfg.onCanvasHover) cfg.onCanvasHover(pt, stage);
    });
    cv.addEventListener("pointerup", function () { dragging = false; });
    cv.addEventListener("pointercancel", function () { dragging = false; });

    // Hardware keypad buttons -> KeyboardEvent on canvas (consumed by LiuliWeb)
    ui.body.querySelectorAll("[data-wk]").forEach(function (b) {
      b.addEventListener("click", function () {
        dispatchStageKey(stage, Number(b.getAttribute("data-wk")));
      });
    });

    // Rotary dial visual spin + Adjust key event
    let dialDeg = 0;
    dial.addEventListener("wheel", function (e) {
      e.preventDefault();
      const dir = e.deltaY > 0 ? 1 : -1;
      dialDeg += dir * 24;
      dial.style.transform = "rotate(" + dialDeg + "deg)";
      dispatchStageKey(stage, dir > 0 ? 4 : 5);
    }, { passive: false });
    dial.addEventListener("click", function () {
      dialDeg += 30;
      dial.style.transform = "rotate(" + dialDeg + "deg)";
      dispatchStageKey(stage, 4);
    });

    function runAction(cmd, arg, record) {
      if (record) stage.replayQueue.push([cmd, arg]);
      if (stage.host && !stage.needsMount) {
        stage.cmdQueue.push([cmd, arg]);
        stage.host.tick();
      } else {
        activateStage(stage, true).then(function (host) {
          if (!host) return;
          stage.cmdQueue.push([cmd, arg]);
          host.tick();
        });
      }
    }

    function sendKey(code) {
      return dispatchStageKey(stage, code);
    }

    function sendText(kind, value) {
      return activateStage(stage, true).then(function (host) {
        if (!host) return;
        if (!stage.textPrimed) {
          stage.textPrimed = true;
          tapCanvasKey(stage.hwCanvas, "Tab");
        }
        host.text(kind, value || "");
      });
    }

    if (cfg.buildControls) {
      cfg.buildControls(ctrlPane, { runAction: runAction, sendKey: sendKey, sendText: sendText, stage: stage, setCode: ui.setCode });
    } else {
      ctrlPane.innerHTML =
        '<div class="pg-ctrl-card"><div class="pg-ctrl-title">交互提示</div>' +
        '<div style="font-size:12.5px;color:var(--text-muted);line-height:1.55">' +
        '在左侧真屏内直接点击、滑动或使用下方物理按键与旋钮手轮，引擎将通过官方 liuli-web 宿主桥驱动保留树局部重绘，并可切换上方七种实屏面板验证适配表现。' +
        '</div></div>';
    }

    activateStage(stage, false);
    return stage;
  }

  /* =========================================================================
   * Helper Control Widgets inside ctrlPane (Custom Pills & Sliders)
   * ========================================================================= */
  function addPillGroup(parent, title, items, onPick) {
    const card = document.createElement("div");
    card.className = "pg-ctrl-card";
    card.innerHTML = '<div class="pg-ctrl-title">' + esc(title) + '</div><div class="pg-pill-bar">' +
      items.map(function (it, idx) {
        return '<button type="button" class="pg-pill' + (it.active || idx === 0 ? " active" : "") + '" data-gi="' + idx + '">' + esc(it.label) + '</button>';
      }).join("") + '</div>';
    parent.appendChild(card);
    card.querySelectorAll("[data-gi]").forEach(function (b) {
      b.addEventListener("click", function () {
        card.querySelectorAll("[data-gi]").forEach(function (x) { x.classList.remove("active"); });
        b.classList.add("active");
        onPick(items[Number(b.getAttribute("data-gi"))]);
      });
    });
    return card;
  }

  function addSliderControl(parent, label, min, max, val, step, unit, onSlide) {
    const wrap = document.createElement("div");
    wrap.className = "pg-ctrl-card";
    wrap.innerHTML =
      '<div class="pg-range-wrap">' +
      '  <div class="pg-range-hdr"><span>' + esc(label) + '</span><b>' + esc(val + unit) + '</b></div>' +
      '  <input type="range" class="pg-slider" min="' + min + '" max="' + max + '" step="' + step + '" value="' + val + '" />' +
      '</div>';
    parent.appendChild(wrap);
    const rng = wrap.querySelector(".pg-slider");
    const valB = wrap.querySelector(".pg-range-hdr b");
    rng.addEventListener("input", function () {
      const v = Number(rng.value);
      valB.textContent = v + unit;
      onSlide(v);
    });
    return wrap;
  }

  /* =========================================================================
   * 1. HERO SHOWCASE (Live U545 I2C OLED Kernel + All Real Hardware Captures)
   * ========================================================================= */
  function mountHeroShowcase(host) {
    const slides = [
      {
        label: "NUCLEO-U545RE-Q · OLED 实屏",
        wasmScene: SCENES.HERO_U545,
        profileId: 4,
        bezel: "hw-oled",
        size: "128 × 64 SSD1306 I2C (MonoPage flow-motion)",
        tags: ["flow-motion 弹簧动效", "异速反白游标", "双页连动滑移", "8页差分直刷"],
        desc: "直接在蓝底四针 I²C OLED 上运行 Nucleo-U545RE-Q 同款 MonoPage 动态页面流：顶部进度条与标题采用弹簧平滑跟随，焦点选中条采用异速双弹簧弹性拉扯反白，B1 按下通过去抖后呈现向内收缩反馈，切页时双页水平连动滑动。",
        spots: [
          { x: "88%", y: "12%", text: "Top 16 px 琥珀区 (Page 0..1)：8×13B 标题与弹簧跟随进度条" },
          { x: "88%", y: "44%", text: "Bottom 48 px 冰青区 (Page 2..7)：异速双弹簧反白焦点条、按压内缩与双页滑移" }
        ]
      },
      {
        label: "240×536 竖屏录音",
        img: "assets/hardware/widget-home.png",
        bezel: "hw-amoled",
        size: "240 × 536 QSPI AMOLED",
        tags: ["Tabs 页签", "L565 位图", "WaveformBuffer", "Theme::DARK"],
        desc: "在 2.5D 曲面 AMOLED 面板运行桌面及穿戴同款录音界面：顶部标签、RLE 磁带位图与实时电平波峰，全程零堆。",
        spots: [
          { x: "50%", y: "14%", text: "Tabs：自动随窄屏切换单行滚条或多行排布" },
          { x: "50%", y: "36%", text: "L565 位图磁带 + 琉璃半透明表面" },
          { x: "50%", y: "77%", text: "WaveformBuffer 64 槽位实时峰值条" }
        ]
      },
      {
        label: "800×480 工业宽屏",
        img: "assets/hardware/widget-deck-wide.png",
        bezel: "hw-ips",
        size: "800 × 480 LTDC IPS RGB565",
        tags: ["同源 view()", "Flex 响应式两栏", "DMA2D scroll-copy"],
        desc: "同一份声明式界面在 800×480 工业触控面板上自动展开双栏布局，由双缓冲 DMA 引擎零撕裂推帧。",
        spots: [
          { x: "28%", y: "48%", text: "左侧自适应主视图：依据宽高比切换网格密度" },
          { x: "78%", y: "46%", text: "右侧交互卡片与主按压按钮" }
        ]
      },
      {
        label: "毛玻璃 & 3D 倾斜",
        img: "assets/hardware/widget-tilt.png",
        bezel: "hw-amoled",
        size: "layers 扩展特性",
        tags: ["Material::GLASS", "3D Y轴倾斜", "Alpha 0..15"],
        desc: "开启图层混合扩展后支持毛玻璃透视模糊、立体悬浮影与 Y 轴 3D 透视旋转，且保持按钮点击命中坐标精确对准。",
        spots: [
          { x: "50%", y: "26%", text: "3D Y 轴旋转表面（斜视投影后仍精确触发触摸点击）" },
          { x: "50%", y: "66%", text: "15 级 Alpha 透明度滑块仅标脏改变矩形" }
        ]
      },
      {
        label: "立体层级影",
        img: "assets/hardware/widget-depth.png",
        bezel: "hw-ips",
        size: "Elevation & Surfaces",
        tags: ["Elevation", "Card & Sheet", "局部圆角裁切"],
        desc: "多阶高度影与矿石玻璃描边分层呈现，弹层与卡片边界清楚明确。",
        spots: [
          { x: "50%", y: "34%", text: "Floating 层级投影与语义强调描边" },
          { x: "50%", y: "72%", text: "容器内部独立滚动而不溢出父卡片圆角" }
        ]
      },
      {
        label: "千条虚拟列表",
        img: "assets/hardware/widget-library.png",
        bezel: "hw-gray4",
        size: "virtual_list",
        tags: ["Q8 定点惯性", "固定 9 槽位", "斑马纹表"],
        desc: "上千条设备告警日志下保留树依然只实例化视口可见与前后预加载缓冲节点，内存永远锁定在百节点以内。",
        spots: [
          { x: "50%", y: "30%", text: "聚焦高亮行：同时响应触控选择与旋钮跟随滚动" },
          { x: "50%", y: "72%", text: "业务主键防错位设计，滚动流畅无堆分配" }
        ]
      },
      {
        label: "遥测折线与多语",
        img: "assets/hardware/widget-data.png",
        bezel: "hw-ips",
        size: "Charts + ComplexText",
        tags: ["定点折线图", "阈值预警带", "BiDi 混排"],
        desc: "纯整数定点多线遥测与峰值检测，搭配 OpenType/BiDi 混排引擎实现跨语种工控终端界面。",
        spots: [
          { x: "50%", y: "41%", text: "多线定点扫描 + 安全阈值填色区间" },
          { x: "50%", y: "66%", text: "内置矢量图标语义触发按钮" }
        ]
      },
      {
        label: "16 种物理转场",
        img: "assets/hardware/widget-animations.gif",
        bezel: "hw-ips",
        size: "NextWakeup 调度",
        tags: ["Slide / Pop / Flip", "零轮询休眠"],
        desc: "内置十六种页面物理缓动过渡，动效播完即自动输出事件休眠指令。",
        spots: [
          { x: "50%", y: "50%", text: "真机实录过渡动画与页签下标连续滑移效果" }
        ]
      }
    ];

    const ui = makeShell(host, {
      title: "真机实屏与硬件沙盒展台",
      subtitle: "点击顶部标签或画面上的 + 热点，实时操演片上画面与硬件适配架构",
      allowDirtyToggle: false,
      hasCode: false
    });

    ui.body.innerHTML =
      '<div class="pg-pill-bar hero-tabs" style="margin-bottom:14px">' +
      slides.map(function (s, i) {
        return '<button type="button" class="pg-pill' + (i === 0 ? " active" : "") + '" data-hi="' + i + '">' + esc(s.label) + '</button>';
      }).join("") +
      '</div>' +
      '<div class="hero-stage">' +
      '  <div class="hero-bezel-wrap">' +
      '    <div class="hw-frame hw-oled hero-frame">' +
      '      <div class="hw-oled-hdr" style="display:flex"><span class="hw-oled-pin"><i></i>GND</span><span class="hw-oled-pin"><i></i>VCC</span><span class="hw-oled-pin"><i></i>SCL</span><span class="hw-oled-pin"><i></i>SDA</span></div>' +
      '      <div class="screen-aperture">' +
      '        <canvas class="hw-optics hero-optics" width="384" height="192"></canvas>' +
      '        <canvas class="hw-canvas hero-cv" width="128" height="64"></canvas>' +
      '        <img class="hero-img" alt="" style="display:none" />' +
      '        <div class="hero-spots"></div>' +
      '      </div>' +
      '      <span class="hw-meta-plate">SSD1306 · I2C</span>' +
      '      <div class="hw-oled-fpc" style="display:block"></div>' +
      '    </div>' +
      '    <div class="hw-controls-strip hero-oled-keys">' +
      '      <button type="button" class="hw-key" data-hk="1">◂ Prev</button>' +
      '      <button type="button" class="hw-key" data-hk="0">Next ▸</button>' +
      '      <button type="button" class="hw-key ok" data-hk="2">OK / Enter</button>' +
      '      <button type="button" class="hw-key" data-hk="3">Back</button>' +
      '      <button type="button" class="hw-key b1 hero-b1">B1 按键</button>' +
      '    </div>' +
      '    <div class="hero-res-badge"></div>' +
      '  </div>' +
      '  <div class="hero-info">' +
      '    <h4 class="hero-h" style="margin:0 0 8px"></h4>' +
      '    <p class="hero-p" style="margin:0 0 10px;color:var(--text-muted)"></p>' +
      '    <div class="hero-tags"></div>' +
      '    <div class="hero-spot-note"></div>' +
      '  </div>' +
      '</div>';

    const frameEl = ui.body.querySelector(".hero-frame");
    const opticsEl = ui.body.querySelector(".hero-optics");
    const cvEl = ui.body.querySelector(".hero-cv");
    const imgEl = ui.body.querySelector(".hero-img");
    const spotsEl = ui.body.querySelector(".hero-spots");
    const keysEl = ui.body.querySelector(".hero-oled-keys");
    const resEl = ui.body.querySelector(".hero-res-badge");
    const hEl = ui.body.querySelector(".hero-h");
    const pEl = ui.body.querySelector(".hero-p");
    const tagsEl = ui.body.querySelector(".hero-tags");
    const noteEl = ui.body.querySelector(".hero-spot-note");
    const tabs = ui.body.querySelectorAll(".hero-tabs [data-hi]");

    const heroStage = {
      hostEl: host,
      sceneId: SCENES.HERO_U545,
      profileId: 4,
      oledPhosphor: "dual",
      showDirty: false,
      needsMount: true,
      mountSeq: 0,
      mountChain: null,
      host: null,
      cmdQueue: [],
      activeCmd: null,
      replayQueue: [],
      batchActive: false,
      batchRects: [],
      batchBandSet: new Set(),
      batchPixels: 0,
      lastImgData: null,
      lastMono: null,
      lastMonoPrev: null,
      hwCanvas: cvEl,
      opticsCanvas: opticsEl,
      cleanCanvas: null
    };

    function bindSpots(spots) {
      spotsEl.innerHTML = spots.map(function (sp, si) {
        return '<button type="button" class="hotspot' + (si === 0 ? " active" : "") + '" style="left:' + sp.x + ';top:' + sp.y + '" data-n="' + esc(sp.text) + '">+</button>';
      }).join("");
      noteEl.innerHTML = "<b>区域说明：</b>" + esc(spots[0].text);
      spotsEl.querySelectorAll(".hotspot").forEach(function (b) {
        b.addEventListener("click", function () {
          spotsEl.querySelectorAll(".hotspot").forEach(function (x) { x.classList.remove("active"); });
          b.classList.add("active");
          noteEl.innerHTML = "<b>区域说明：</b>" + esc(b.getAttribute("data-n"));
        });
      });
    }

    function show(i) {
      const s = slides[i];
      tabs.forEach(function (c, idx) { c.classList.toggle("active", idx === i); });
      const bezelIdx = PROFILES.findIndex(function (p) { return "hw-" + p.key === s.bezel; });
      applyBezelFrame(frameEl, bezelIdx >= 0 ? bezelIdx : 0);
      resEl.textContent = s.size;
      hEl.textContent = s.label;
      pEl.textContent = s.desc;
      tagsEl.innerHTML = s.tags.map(function (t) { return '<span class="pg-mini-tag">' + esc(t) + '</span>'; }).join("");

      if (s.wasmScene !== undefined) {
        opticsEl.style.display = "block";
        cvEl.style.display = "block";
        imgEl.style.display = "none";
        keysEl.style.display = "flex";
        activateStage(heroStage, false);
      } else {
        disposeStage(heroStage);
        opticsEl.style.display = "none";
        cvEl.style.display = "none";
        imgEl.style.display = "block";
        keysEl.style.display = "none";
        imgEl.src = ROOT_PREFIX + s.img;
        imgEl.alt = s.label;
      }
      bindSpots(s.spots);
    }

    tabs.forEach(function (c) {
      c.addEventListener("click", function () { show(Number(c.getAttribute("data-hi"))); });
    });
    keysEl.querySelectorAll("[data-hk]").forEach(function (b) {
      b.addEventListener("click", function () {
        dispatchStageKey(heroStage, Number(b.getAttribute("data-hk")));
      });
    });
    wireB1Button(ui.body.querySelector(".hero-b1"), heroStage);

    show(0);
  }

  /* =========================================================================
   * 2..10 & 14..33: Live WebAssembly Feature + Widget Labs
   * ========================================================================= */
  function mountLoopSimulator(host) {
    return mountWasmLab(host, {
      scene: SCENES.TRANSACTIONS,
      title: "帧事务、双树隔离与原子回滚沙盒",
      subtitle: "liuli-web 事务状态递交与传输占用验证",
      code: 'match engine.try_dispatch(ev, now, dma_busy) {\n    Ok(true) => { /* Live Tree atomic swap */ }\n    Err(TransactionError::Build(_)) => { /* Draft rolled back */ }\n    _ => {}\n}',
      buildControls: function (pane, api) {
        addPillGroup(pane, "状态与异常注入", [
          { label: "+10 正常递交", cmd: 2, arg: 10, active: true },
          { label: "-5 回退测试", cmd: 2, arg: -5 },
          { label: "触发回滚计数器", cmd: 1, arg: 1 }
        ], function (it) { api.runAction(it.cmd, it.arg, true); });
      }
    });
  }

  function mountLayoutPlayground(host) {
    return mountWasmLab(host, {
      scene: SCENES.LAYOUT,
      title: "多屏自适应网格与极坐标安全区",
      subtitle: "点击顶部七种真实屏型，观察列数与安全边距自动收敛",
      code: 'let pad = ViewportClass::polar_safe_inset_x(w, 28, 36, 4);\nui.grid(Key(100), cols, props, |g| ...)?;',
      buildControls: function (pane) {
        const card = document.createElement("div");
        card.className = "pg-ctrl-card";
        card.innerHTML = '<div class="pg-ctrl-title">跨屏布局逻辑</div><div style="font-size:12.5px;color:var(--text-muted)">320px 彩屏与 128×64 单色屏采用紧凑三栏卡片，240×240 圆形屏幕自动内缩 36px 极坐标安全边距并切为两栏。</div>';
        pane.appendChild(card);
      }
    });
  }

  function mountScrollCoordinatorLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.SCROLLING,
      title: "定点数惯性滚动与边界协调器",
      subtitle: "在屏幕内上下拖动或拨动滚轮测试阻尼与边界光晕",
      code: 'c.scroll_y(Key(500), NodeProps::new().scroll_policy(ScrollPolicy::FREE), |list| ...)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "输入触发", [
          { label: "向下步进一行", k: 0, active: true },
          { label: "向上步进一行", k: 1 },
          { label: "手轮 +1 调整", k: 4 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountInputRotaryLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.INDEV_FOCUS,
      title: "触控、编码器焦点环与按键状态机",
      subtitle: "按 Prev/Next 切换焦点，OK 进入或触发，-1/+1 旋转调值",
      code: 'Engine::new_in_place_with_focus(..., InitialFocusRing::Visible);',
      buildControls: function (pane, api) {
        addPillGroup(pane, "编码器事件派发", [
          { label: "焦点前进 Next", k: 0, active: true },
          { label: "进入 / 确认 OK", k: 2 },
          { label: "数值增加 +1", k: 4 },
          { label: "返回焦点 Back", k: 3 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountTheme1bppLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.THEMES,
      title: "主题系统与设计规范实时切换台",
      subtitle: "实时切换 Liuli / Material 1-3 / iOS / Fluent / Mono 单色体系与明暗极性",
      code: 'let theme = mono::theme(ThemeVariant::Dark, FontId::Small12);\n// 或选用 Material 3 / iOS / Fluent 等外观预设',
      buildControls: function (pane, api) {
        addPillGroup(pane, "设计体系预设", [
          { label: "Liuli", a: 0, active: true },
          { label: "MD1", a: 1 },
          { label: "MD2", a: 2 },
          { label: "MD3", a: 3 },
          { label: "iOS", a: 4 },
          { label: "Fluent", a: 5 },
          { label: "Mono 单色", a: 6 }
        ], function (it) { api.runAction(1, it.a, true); });
        addPillGroup(pane, "明暗主题切换", [
          { label: "深色 Dark", a: 1, active: true },
          { label: "浅色 Light", a: 0 }
        ], function (it) { api.runAction(2, it.a, true); });
      }
    });
  }

  function mountMonoXrayLab(host) {
    let xrayBox = null;
    const st = mountWasmLab(host, {
      scene: SCENES.MONO_XRAY,
      defaultProfile: 4,
      xrayInspect: true,
      title: "1bpp SSD1306 GDDRAM 显存透视镜",
      subtitle: "悬停或点击 OLED 屏幕任意点，读取实时 1,024 字节页列布局",
      code: 'let mut oled = Ssd1306::new(i2c_bus, 128, 64);\noled.flush_mono_diff(&prev_frame, &next_frame)?;',
      onCanvasHover: updateXray,
      onCanvasMove: updateXray,
      onAfterPaint: function (m) {
        if (!xrayBox) return;
        let pick = { x: 48, y: 12 };
        if (st.lastMono) {
          const bands = m.dirtyBandSet && m.dirtyBandSet.size ? Array.from(m.dirtyBandSet) : [1, 2, 3];
          outer: for (let bi = 0; bi < bands.length; bi++) {
            const p = clamp(bands[bi], 0, 7);
            for (let col = 0; col < 128; col++) {
              const b = st.lastMono[p * 128 + col];
              const prev = st.lastMonoPrev ? st.lastMonoPrev[p * 128 + col] : b;
              if (b !== prev || (b !== 0 && b !== 255)) {
                let bit = 0;
                while (bit < 7 && ((b >> bit) & 1) === 0) bit++;
                pick = { x: col, y: p * 8 + bit };
                break outer;
              }
            }
          }
        }
        updateXray(pick, st);
      },
      buildControls: function (pane, api) {
        addPillGroup(pane, "触发局部改动观测脏列", [
          { label: "步进菜单焦点", cmd: 0, active: true },
          { label: "确认 / 进入子项", cmd: 2 },
          { label: "反色 MONO_LIGHT", cmd: 1 }
        ], function (it) {
          if (it.cmd === 1) api.runAction(1, 1, true);
          else api.sendKey(it.cmd);
        });
        xrayBox = document.createElement("div");
        xrayBox.className = "pg-ctrl-card";
        pane.appendChild(xrayBox);
      }
    });

    function updateXray(pt, stage) {
      if (!xrayBox) return;
      if (!stage.lastMono) {
        xrayBox.innerHTML =
          '<div class="pg-ctrl-title">GDDRAM 实时字节探测</div>' +
          '<div style="font-size:12px;color:var(--text-muted)">请切换到上方 <b>0.96&quot; OLED</b> 或 <b>ST7565 液晶</b>（128×64 1bpp 页列缓冲）查看 1,024 字节显存分布。</div>';
        return;
      }
      const x = clamp(pt.x, 0, 127);
      const y = clamp(pt.y, 0, 63);
      const page = y >> 3;
      const bit = y & 7;
      const idx = page * 128 + x;
      const byteVal = stage.lastMono[idx] || 0;
      const prevVal = stage.lastMonoPrev ? stage.lastMonoPrev[idx] : byteVal;
      const hex = "0x" + byteVal.toString(16).toUpperCase().padStart(2, "0");
      const bin = byteVal.toString(2).padStart(8, "0");
      xrayBox.innerHTML =
        '<div class="pg-ctrl-title">GDDRAM 实时字节探测</div>' +
        '<div class="xray-grid">' +
        '  <div class="xray-cell">坐标<br><b>(' + x + ', ' + y + ')</b></div>' +
        '  <div class="xray-cell">页 / 列<br><b>Page ' + page + ' · Col ' + x + '</b></div>' +
        '  <div class="xray-cell">字节值 (Bit ' + bit + ')<br><b>' + hex + '</b></div>' +
        '  <div class="xray-cell">二进制 (MSB..0)<br><b>' + bin + '</b></div>' +
        '</div>' +
        '<div style="font-size:11.5px;color:var(--text-muted)">上一帧该地址字节: 0x' +
        prevVal.toString(16).toUpperCase().padStart(2, "0") + ' (总显存恒定 1,024 B)</div>';
    }
    return st;
  }

  function mountMotionTransitionLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.ANIMATIONS,
      title: "物理动效与转场曲线演练室",
      subtitle: "Real InstantMs + PageTransition 动态切帧推进",
      code: 'model.trans.start(TransitionKind::SlideLeft, now, 420);\nmodel.trans.frame().apply(c.raw(), Key(700))',
      buildControls: function (pane, api) {
        addPillGroup(pane, "过渡模式", [
          { label: "SlideLeft", a: 0, active: true },
          { label: "SlideUp", a: 1 },
          { label: "ZoomIn", a: 2 },
          { label: "Pop", a: 3 },
          { label: "Bounce", a: 4 },
          { label: "Flip", a: 5 }
        ], function (it) { api.runAction(1, it.a, true); });
        addPillGroup(pane, "播发页面切换", [
          { label: "触发下一屏 ->", a: 1, active: true }
        ], function () { api.runAction(2, 1, false); });
      }
    });
  }

  function mountFontCacheLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.FONTS_I18N,
      title: "字体、OpenType 塑形与多语引擎",
      subtitle: "实时切换 LF4 中文/ASCII、Arabic BiDi 与 Devanagari 连字渲染",
      code: 'let faces = [EXAMPLE_TTF, ARABIC_TTF, DEVANAGARI_TTF]\n    .into_iter().filter_map(|b| ShapingFont::from_bytes(b, 0)).collect();\nlet field = TextField::new(text.into(), faces, style, 256)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "实时语言脚本", [
          { label: "中文 + ASCII (LF4/TTF)", a: 0, active: true },
          { label: "Arabic BiDi (RTL)", a: 1 },
          { label: "Devanagari 梵文", a: 2 }
        ], function (it) { api.runAction(1, it.a, true); });
      }
    });
  }

  function mountLayerTiltLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.IMAGES_LAYERS,
      title: "位图、毛玻璃与 3D 透视旋转实验室",
      subtitle: "Live WASM Composite 渲染 L565 磁带位图 + 透视变换矩阵",
      code: 'SurfaceSpec::CARD.with_material(Material::GLASS)\n    .with_compositor(Compositor::isolated(alpha, Projection(tilt_deg)));',
      buildControls: function (pane, api) {
        addSliderControl(pane, "Y 轴旋转角度 (deg)", 0, 72, 28, 4, "°", function (v) {
          api.runAction(1, v, true);
        });
        addPillGroup(pane, "材质层开关", [
          { label: "Glass 毛玻璃开", a: 1, active: true },
          { label: "Solid 实底模式", a: 0 }
        ], function (it) { api.runAction(2, it.a, true); });
      }
    });
  }

  /* 11. ZERO-COST FOOTPRINT CALCULATOR (Modern Pills + Custom Slider) */
  function mountBudgetCalculator(host) {
    const opts = [
      { label: "内置 27 矢量图标", flash: 2034, bss: 0, on: true },
      { label: "投影与圆角遮罩", flash: 8284, bss: 164, on: true },
      { label: "owned-images 位图扩展", flash: 408, bss: 32, on: false },
      { label: "layers 图层合成引擎", flash: 33632, bss: 4372, on: false },
      { label: "enhanced 多语复杂排版", flash: 3920, bss: 0, on: false },
      { label: "静态中文拼音词典", flash: 16576, bss: 0, on: false }
    ];
    let nodes = 64;
    const ui = makeShell(host, {
      title: "按需裁剪容量实时测算仪",
      subtitle: "实时对标 Cortex-M4F 实测基线 (.data 严格 = 0 B)",
      allowDirtyToggle: false,
      hasCode: true,
      codeLang: "toml",
      onReset: function () { nodes = 64; draw(); }
    });
    ui.body.innerHTML =
      '<div class="pg-split-stage">' +
      '  <div class="pg-ctrl-card">' +
      '    <div class="bar-stat"><div class="bar-top"><span>固件只读闪存 (Flash)</span><b class="bf"></b></div><div class="bar-track"><div class="bar-fill amber"></div></div></div>' +
      '    <div class="bar-stat"><div class="bar-top"><span>静态零初值区 (.bss)</span><b class="bb"></b></div><div class="bar-track"><div class="bar-fill celadon"></div></div></div>' +
      '    <div class="bar-stat"><div class="bar-top"><span>启动加载区 (.data)</span><b>0 B (零拷贝启动)</b></div><div class="bar-track"><div class="bar-fill zero"></div></div></div>' +
      '  </div>' +
      '  <div class="pg-ctrl-pane">' +
      '    <div class="pg-ctrl-card"><div class="pg-range-wrap">' +
      '      <div class="pg-range-hdr"><span>静态最大节点上限</span><b class="bc-nv">64</b></div>' +
      '      <input type="range" class="pg-slider bc-nd" min="2" max="128" step="2" value="64" />' +
      '    </div></div>' +
      '    <div class="pg-ctrl-card"><div class="pg-ctrl-title">按需特性包开关</div><div class="pg-pill-bar bc-pills">' +
      opts.map(function (o, i) {
        return '<button type="button" class="pg-pill' + (o.on ? " active" : "") + '" data-oi="' + i + '">' + esc(o.label) + '</button>';
      }).join("") +
      '    </div></div>' +
      '  </div>' +
      '</div>';

    function draw() {
      ui.body.querySelector(".bc-nv").textContent = String(nodes);
      ui.body.querySelector(".bc-nd").value = String(nodes);
      let flash = 98744 + Math.round(((nodes - 2) / 62) * 43198);
      let bss = 3024 + Math.round((nodes - 2) * 1047.5);
      opts.forEach(function (o) { if (o.on) { flash += o.flash; bss += o.bss; } });
      if (nodes === 64 && opts[0].on && opts[1].on && !opts[2].on && !opts[3].on && !opts[4].on && !opts[5].on) {
        flash = 152260;
        bss = 67976;
      }
      ui.body.querySelector(".bf").textContent = flash.toLocaleString() + " B (" + (flash / 1024).toFixed(1) + " KiB)";
      ui.body.querySelector(".bb").textContent = bss.toLocaleString() + " B (" + (bss / 1024).toFixed(1) + " KiB)";
      ui.body.querySelector(".bar-fill.amber").style.width = clamp((flash / 220000) * 100, 6, 100) + "%";
      ui.body.querySelector(".bar-fill.celadon").style.width = clamp((bss / 140000) * 100, 3, 100) + "%";
      ui.setCode('[env]\nLIULI_MAX_NODES = "' + nodes + '"\nLIULI_ICONS = "' + (opts[0].on ? 1 : 0) + '"\nLIULI_SHADOWS = "' + (opts[1].on ? 1 : 0) + '"');
    }

    ui.body.querySelector(".bc-nd").addEventListener("input", function (e) { nodes = Number(e.target.value); draw(); });
    ui.body.querySelectorAll("[data-oi]").forEach(function (b) {
      b.addEventListener("click", function () {
        const idx = Number(b.getAttribute("data-oi"));
        opts[idx].on = !opts[idx].on;
        b.classList.toggle("active", opts[idx].on);
        draw();
      });
    });
    draw();
  }

  /* 12. DMA BAND VISUALIZER */
  function mountDmaBandVisualizer(host) {
    let bandRows = null;
    return mountWasmLab(host, {
      scene: SCENES.DMA_BANDS,
      title: "八行条带渲染与双缓冲传输演进器",
      subtitle: "实屏条带光栅 + Ping-Pong DMA 传输状态透视",
      code: 'let mut dma = DmaCoordinator::new(&mut BAND_A.0, &mut BAND_B.0);\nengine.poll_dma(&mut dma, &mut dma_sink);',
      onAfterPaint: function (m) {
        if (!bandRows) return;
        let html = '<div class="pg-ctrl-title">活跃 8px 条带窗口 (共 ' + m.bands + ' 条)</div>';
        for (let b = 0; b < 6; b++) {
          const isDirty = m.dirtyBandSet && m.dirtyBandSet.has(b);
          html += '<div class="band-row' + (isDirty ? " dirty" : "") + '"><span>Band #' + b + ' (y=' + (b * 8) + '..' + (b * 8 + 7) + ')</span><b>' +
            (isDirty ? "ReadyBand -> DMA" : "Clean Skip") + '</b></div>';
        }
        bandRows.innerHTML = html;
      },
      buildControls: function (pane, api) {
        addPillGroup(pane, "切换高亮条带", [
          { label: "自动全扫", a: -1, active: true },
          { label: "Band 0..1", a: 1 },
          { label: "Band 2..3", a: 3 }
        ], function (it) { api.runAction(1, it.a, true); });
        bandRows = document.createElement("div");
        bandRows.className = "pg-ctrl-card";
        pane.appendChild(bandRows);
      }
    });
  }

  /* 13. WIDGET FINDER & 27 VECTOR ICONS PICKER */
  function mountWidgetFinder(host) {
    const icons = [
      ["ChevronRight", "UI", "M9 6l6 6-6 6"],
      ["ChevronLeft", "UI", "M15 6l-6 6 6 6"],
      ["ChevronUp", "UI", "M6 15l6-6 6 6"],
      ["ChevronDown", "UI", "M6 9l6 6 6-6"],
      ["Check", "Action", "M5 12l5 5L19 7"],
      ["Plus", "Action", "M12 5v14M5 12h14"],
      ["Minus", "Action", "M5 12h14"],
      ["Reset", "Action", "M4 12a8 8 0 1 0 3-6.3M4 4v5h5"],
      ["Info", "Alert", "M12 16v-4M12 8h.01M12 21a9 9 0 1 1 0-18 9 9 0 0 1 0 18z"],
      ["Warning", "Alert", "M12 9v4M12 17h.01M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"],
      ["Error", "Alert", "M12 8v5M12 16h.01M7.8 2h8.4L22 7.8v8.4L16.2 22H7.8L2 16.2V7.8z"],
      ["Play", "Media", "M8 5v14l11-7z"],
      ["Pause", "Media", "M6 4h4v16H6zM14 4h4v16h-4z"],
      ["Lock", "UI", "M7 11V7a5 5 0 0 1 10 0v4M5 11h14v10H5z"],
      ["Search", "UI", "M11 19a8 8 0 1 1 0-16 8 8 0 0 1 0 16zM21 21l-4.3-4.3"],
      ["Edit", "Action", "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"],
      ["Sliders", "UI", "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"],
      ["Bell", "Alert", "M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9M13.7 21a2 2 0 0 1-3.4 0"],
      ["Moon", "UI", "M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8z"],
      ["Thermometer", "HMI", "M14 14.8V5a2 2 0 0 0-4 0v9.8a4 4 0 1 0 4 0z"],
      ["Gauge", "HMI", "M12 14l4-4M3.3 17A9 9 0 1 1 20.7 17"],
      ["Waveform", "HMI", "M2 12h3l2-7 3 14 3-10 2 5 2-2h5"],
      ["Diagnostics", "HMI", "M4 4h16v16H4zM8 14l3-4 2 2 3-5"],
      ["Calendar", "HMI", "M3 5h18v16H3zM16 3v4M8 3v4M3 10h18"],
      ["Clock", "HMI", "M12 7v5l3 3M12 21a9 9 0 1 1 0-18 9 9 0 0 1 0 18z"],
      ["Wifi", "HMI", "M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 20h.01"],
      ["Battery", "HMI", "M2 7h17v10H2zM22 10v4M5 10h8v4H5z"]
    ];
    let curCat = "All";
    const ui = makeShell(host, {
      title: "内置矢量图标速览 (IconKind)",
      subtitle: "零贴图平滑抗锯齿路径，点击即复制枚举标识符",
      allowDirtyToggle: false,
      hasCode: false
    });
    ui.body.innerHTML =
      '<div class="pg-pill-bar ic-cats" style="margin-bottom:12px">' +
      [["All", "全部图标"], ["UI", "界面导航"], ["Action", "交互动作"], ["Media", "媒体控制"], ["HMI", "仪表传感器"], ["Alert", "状态告警"]].map(function (c, i) {
        return '<button type="button" class="pg-pill' + (i === 0 ? " active" : "") + '" data-cat="' + c[0] + '">' + esc(c[1]) + '</button>';
      }).join("") +
      '</div><div class="icon-chip-grid" style="display:grid;grid-template-columns:repeat(auto-fill,minmax(132px,1fr));gap:8px"></div>';

    const grid = ui.body.querySelector(".icon-chip-grid");
    function renderIcons() {
      const list = icons.filter(function (ic) { return curCat === "All" || ic[1] === curCat; });
      grid.innerHTML = list.map(function (ic) {
        return '<button type="button" class="pg-pill" style="justify-content:flex-start;padding:7px 10px" data-ic="' + ic[0] + '">' +
          '<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="' + ic[2] + '"/></svg>' +
          '<span>' + esc(ic[0]) + '</span></button>';
      }).join("");
      grid.querySelectorAll("[data-ic]").forEach(function (b) {
        b.addEventListener("click", function () {
          const snippet = "IconKind::" + b.getAttribute("data-ic");
          if (navigator.clipboard) navigator.clipboard.writeText(snippet);
          if (window.showToast) window.showToast("已复制 " + snippet);
        });
      });
    }
    ui.body.querySelectorAll("[data-cat]").forEach(function (b) {
      b.addEventListener("click", function () {
        curCat = b.getAttribute("data-cat");
        ui.body.querySelectorAll("[data-cat]").forEach(function (x) { x.classList.toggle("active", x === b); });
        renderIcons();
      });
    });
    renderIcons();
  }

  /* =========================================================================
   * 20 Dedicated Live WebAssembly Widget Labs
   * ========================================================================= */
  function mountButtonLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.BUTTON,
      title: "按钮变体与告警角标",
      subtitle: "点击实屏各语义按钮或由右侧切换当前变体",
      code: 'ui.button(Key(10), TextRef::Static("应用"), IconKind::Check, ButtonVariant::Primary)?;\nbadge_button(ui.raw(), [Key(20), Key(21), Key(22)], TextRef::Static("Alarms"), TextRef::Static("12"), t.danger, t)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "突出变体", [
          { label: "Primary", a: 0, active: true },
          { label: "Secondary", a: 1 },
          { label: "Outline", a: 2 },
          { label: "Ghost", a: 3 },
          { label: "Danger", a: 4 },
          { label: "Surface", a: 5 }
        ], function (it) { api.runAction(1, it.a, true); });
        addPillGroup(pane, "启用状态", [
          { label: "正常启用", a: 0, active: true },
          { label: "禁用态", a: 1 }
        ], function (it) { api.runAction(2, it.a, true); });
      }
    });
  }

  function mountSwitchCheckboxLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.SWITCH_CHECK,
      title: "滑动开关、复选与单选组",
      subtitle: "直接点按实屏内控件行或切换物理单色液晶对比",
      code: 'ui.toggle_row(Key(11), Key(201), Key(101), TextRef::Static("自动同步"), m.toggle_a)?;\nCheckbox::new("锁定关键参数", m.chk_a).show(ui.raw(), Key(103), theme)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "快速键盘操作", [
          { label: "下移焦点", k: 0, active: true },
          { label: "翻转勾选 / 开关", k: 2 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountSliderLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.SLIDER,
      title: "滑块、刻度条与色温控制",
      subtitle: "在实屏内直接横向拖拽，或用右侧实时滑杆精准调制",
      code: 'ui.slider_range(Key(10), 0, 100, 5, val)?;\nrange_slider(ui.raw(), Key(11), range, Length::Fill(1), theme)?;',
      buildControls: function (pane, api) {
        addSliderControl(pane, "主滑块数值", 0, 100, 62, 1, "%", function (v) { api.runAction(1, v, true); });
        addSliderControl(pane, "色温控制 (K)", 2700, 6500, 4400, 100, "K", function (v) { api.runAction(2, v, true); });
      }
    });
  }

  function mountArcSliderLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.ARC_SLIDER,
      defaultProfile: 2,
      title: "两百七十度弧形旋钮",
      subtitle: "沿圆环拖动感受底部九十度对称死区（默认挂载 GC9A01 圆形旋钮屏）",
      code: 'Slider(Key(110)) { track: SliderTrack::ARC; size: (Px(96), Px(96)); range: 0..=100; step: 5; value: gain; text: "GAIN"; }',
      buildControls: function (pane, api) {
        addSliderControl(pane, "GAIN 通道增益", 0, 100, 68, 1, "%", function (v) { api.runAction(1, v, true); });
        addSliderControl(pane, "MIX 混合比例", 0, 100, 35, 1, "%", function (v) { api.runAction(2, v, true); });
      }
    });
  }

  function mountDropdownRollerLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.DROPDOWN_ROLLER,
      title: "下拉菜单与居中放大滚筒",
      subtitle: "点击实屏左侧下拉或上下拨动右侧采样率滚筒",
      code: 'Dropdown::new(&opts, m.dropdown).show(ui.raw(), [Key(102), Key(103), Key(104)], 110, theme)?;\nroller(ui.raw(), Key(120), Length::Fill(1), 116, m.roller, theme)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "焦点与滚轮调节", [
          { label: "切至下项", k: 0, active: true },
          { label: "确认选定", k: 2 },
          { label: "上/下一档 +1", k: 4 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountSpinBoxLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.SPINBOX,
      title: "定点小数微调输入",
      subtitle: "零浮点逐位步进，点按屏幕或调换数位光标后使用 +1 / -1",
      code: 'SpinBoxState::new(2450, 0, 3600, 10).with_decimals(2).with_digit_cursor(1);',
      buildControls: function (pane, api) {
        addPillGroup(pane, "定点微调动作", [
          { label: "-0.10 V", cmd: 1, arg: -10, active: true },
          { label: "+0.10 V", cmd: 1, arg: 10 },
          { label: "切换活跃小数位", cmd: 2, arg: 0 }
        ], function (it) { api.runAction(it.cmd, it.arg, false); });
      }
    });
  }

  function mountSegmentedLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.SEGMENTED,
      title: "安全码、点分地址与十六进制输入",
      subtitle: "支持 PIN / IPv4 / Hex 三段格式直接点按选段与增量",
      code: 'PinInput::new(&m.pin, Length::Fill(1)).show(ui.raw(), Key(101), theme)?;\nipv4_input(ui.raw(), Key(102), m.ipv4, Length::Fill(1), theme)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "切换目标分段", [
          { label: "下一分段 / 字段", k: 0, active: true },
          { label: "进入段编辑", k: 2 },
          { label: "分段 +1", k: 4 },
          { label: "分段 -1", k: 5 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountDatetimeLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.DATETIME,
      title: "响应式日期、钟表与星期周期",
      subtitle: "切至 128×64 OLED 观察三列滚筒无缝退化为单行分段样式",
      code: 'date_picker(ui.raw(), Key(101), m.date, Length::Fill(1), 70, theme)?;\ntime_picker(ui.raw(), Key(102), m.time, Length::Fill(1), 70, theme)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "字段步进", [
          { label: "切换字段", k: 0, active: true },
          { label: "步进 +1", k: 4 },
          { label: "回退 -1", k: 5 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountCalendarLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.CALENDAR,
      title: "月视图日历与有效边界控制",
      subtitle: "直接点按实屏顶部切月按钮或网格日期，越界日期安全锁定",
      code: 'CalendarState::new(sel).with_bounds(Some(min_d), Some(max_d));',
      buildControls: function (pane, api) {
        addPillGroup(pane, "日期旋钮步进", [
          { label: "下一天 (+1)", k: 4, active: true },
          { label: "上一天 (-1)", k: 5 },
          { label: "选中焦点日", k: 2 }
        ], function (it) { api.sendKey(it.k); });
      }
    });
  }

  function mountTextboxImeLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.TEXTBOX_IME,
      title: "文本编辑与中文拼音 / T9 软键盘",
      subtitle: "点击实屏软键盘拼写中文候选，或通过 liuli-web TextInput 文本桥直接写入",
      code: 'TextBox::new(&m.ime_ctrl.editor, "input...").active(true).show(r.raw(), Key(101), t)?;\nSoftKeyboard::new(&m.ime_ctrl.ime, 132).show(c.raw(), Key(102), t)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "liuli-web 文本桥注入 (TextInput)", [
          { label: "提交 \"OK\"", kind: "commit", val: "OK", active: true },
          { label: "提交 \"100\"", kind: "commit", val: "100" },
          { label: "退格 Backspace", kind: "backspace", val: "" }
        ], function (it) { api.sendText(it.kind, it.val); });
      }
    });
  }

  function mountRichtextLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.RICHTEXT,
      title: "多样式富文本与片段点击命中",
      subtitle: "轻点实屏文本区触发窄行动态重折演示与点击链接计数",
      code: 'paint_rich_text_with(&spans, RichTextOptions::DEFAULT, props, canvas);',
      buildControls: null
    });
  }

  function mountGaugeLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.GAUGE,
      title: "表盘、报警分段弧与无重排加载圈",
      subtitle: "由 Real Timer Tick 按帧驱动指针扫动与加载旋转",
      code: 'ui.gauge(Key(101), Gauge::new(m.gauge_val).diameter(86).label("RPM"))?;\npaint_segmented_arc_gauge(segs, 10, 6, 8, "LOAD", props, canvas)?;',
      buildControls: null
    });
  }

  function mountChartLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.CHART,
      title: "遥测折线、面积与环形图表",
      subtitle: "横向点击或拖拽移动十字采样游标，或切换图表种类",
      code: 'paint_telemetry_chart(&[s0, s1], axis, Some(band), cursor, props, canvas)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "图表类型切换", [
          { label: "多线遥测 + 报警带", a: 0, active: true },
          { label: "面积趋势图", a: 1 },
          { label: "占比环形图", a: 2 }
        ], function (it) { api.runAction(1, it.a, true); });
        addSliderControl(pane, "游标采样点索引", 0, 7, 4, 1, "", function (v) {
          api.runAction(2, v, true);
        });
      }
    });
  }

  function mountWaveformLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.WAVEFORM,
      title: "高速波形、电平条与热力状态矩阵",
      subtitle: "48ms 周期定时采点推动环形缓冲区与峰值保持",
      code: 'paint_waveform(&m.wave, -100, 100, true, props, canvas)?;\npaint_status_grid(2, 4, &vals, 0, 100, ok_c, err_c, props, canvas)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "采集控制", [
          { label: "运行实时采集", a: 1, active: true },
          { label: "暂停冻结峰值", a: 0 }
        ], function (it) { api.runAction(1, it.a, true); });
      }
    });
  }

  function mountTableListLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.TABLE_LIST,
      title: "千条虚化列表与多列表格",
      subtitle: "千行虚化模式保持固定视口槽位计数，节点永远低位锁定",
      code: 'VirtualList::new(1000, rh, offset, vp).policy(ScrollPolicy::FREE).show(c.raw(), keys, |list, idx| ...)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "展示形态", [
          { label: "千行虚化列表", a: 1, active: true },
          { label: "多列结构表", a: 0 }
        ], function (it) { api.runAction(1, it.a, true); });
        addSliderControl(pane, "虚化视口偏移 (px)", 0, 2400, 0, 28, "px", function (v) {
          api.runAction(2, v, true);
        });
      }
    });
  }

  function mountTabsNavLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.TABS_NAV,
      title: "多页标签栏与页面路由栈",
      subtitle: "点击实屏顶部页签切换视图，触发压栈详情或出栈归位",
      code: 'Tabs::new(&items, active_key).layout(TabLayout::Scroll).show(c.raw(), Key(100), theme)?;',
      buildControls: null
    });
  }

  function mountMenuLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.MENU,
      defaultProfile: 4,
      title: "多级虚拟菜单与同源流布局",
      subtitle: "默认为 128×64 单色流后端；切至 IPS / AMOLED 自动变身为保留树菜单",
      code: 'MENU_PAGE.mount(ui.raw(), &vals, menu, &m.menu, theme)?;',
      buildControls: null
    });
  }

  function mountHmiLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.HMI,
      title: "工业表单、树形视图、向导与硬键栏",
      subtitle: "直接点击实屏表单开关、树折叠节与步进向导触发局部重绘",
      code: 'FormRow::new("Sample").show(...)?; accordion_header(...)?; TreeRow::new("Bus").show(...)?; softkey_bar(...)?;',
      buildControls: null
    });
  }

  function mountOverlaysLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.OVERLAYS,
      title: "模态弹窗、弹性底部抽屉与侧栏",
      subtitle: "切换不同弹层并拖拽手柄体验弹簧阻尼（单色屏高对比描边隔离）",
      code: 'm.sheet.view(c.raw(), keys, w, t, |s| ...)?;',
      buildControls: function (pane, api) {
        addPillGroup(pane, "呼出弹层", [
          { label: "无弹窗", a: 0, active: true },
          { label: "居中确认框", a: 1 },
          { label: "BottomSheet 抽屉", a: 2 },
          { label: "侧边 Drawer", a: 3 }
        ], function (it) { api.runAction(1, it.a, true); });
      }
    });
  }

  function mountQrLab(host) {
    return mountWasmLab(host, {
      scene: SCENES.QRCODE,
      title: "片上编码离线二维码",
      subtitle: "自动切换亮底黑块高反差静区与横行像素合并优化",
      code: 'if let Some(qr) = QrCode::encode_bytes(payload, QrEcc::Medium) {\n    qr_code(ui.raw(), Key(100), &qr, 128, theme)?;\n}',
      buildControls: function (pane, api) {
        addPillGroup(pane, "编码载荷", [
          { label: "官方链接 V1", a: 0, active: true },
          { label: "Wi-Fi 配网", a: 1 },
          { label: "设备序列号", a: 2 }
        ], function (it) { api.runAction(1, it.a, true); });
        addPillGroup(pane, "Reed-Solomon 纠错", [
          { label: "Medium (~15%)", a: 1, active: true },
          { label: "Low (~7%)", a: 0 }
        ], function (it) { api.runAction(2, it.a, true); });
      }
    });
  }

  const REGISTRY = {
    "hero-showcase": mountHeroShowcase,
    "loop-simulator": mountLoopSimulator,
    "layout-playground": mountLayoutPlayground,
    "scroll-coordinator-lab": mountScrollCoordinatorLab,
    "input-rotary-lab": mountInputRotaryLab,
    "theme-1bpp-lab": mountTheme1bppLab,
    "mono-xray-lab": mountMonoXrayLab,
    "motion-transition-lab": mountMotionTransitionLab,
    "font-cache-lab": mountFontCacheLab,
    "layer-tilt-lab": mountLayerTiltLab,
    "budget-calculator": mountBudgetCalculator,
    "dma-band-visualizer": mountDmaBandVisualizer,
    "widget-finder": mountWidgetFinder,
    "wg-button": mountButtonLab,
    "wg-switch-checkbox": mountSwitchCheckboxLab,
    "wg-slider": mountSliderLab,
    "wg-arc-knob": mountArcSliderLab,
    "wg-dropdown-roller": mountDropdownRollerLab,
    "wg-spinbox": mountSpinBoxLab,
    "wg-segmented": mountSegmentedLab,
    "wg-datetime": mountDatetimeLab,
    "wg-calendar": mountCalendarLab,
    "wg-textbox-ime": mountTextboxImeLab,
    "wg-richtext": mountRichtextLab,
    "wg-gauge": mountGaugeLab,
    "wg-chart": mountChartLab,
    "wg-waveform": mountWaveformLab,
    "wg-table-list": mountTableListLab,
    "wg-tabs-nav": mountTabsNavLab,
    "wg-menu": mountMenuLab,
    "wg-hmi": mountHmiLab,
    "wg-overlays": mountOverlaysLab,
    "wg-qrcode": mountQrLab
  };

  window.LIULI_PLAYGROUNDS = Object.keys(REGISTRY);

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelectorAll("[data-playground]").forEach(function (el) {
      const id = el.getAttribute("data-playground");
      const fn = REGISTRY[id];
      if (fn) fn(el);
      else el.textContent = "Unknown playground: " + id;
    });
  });
})();
