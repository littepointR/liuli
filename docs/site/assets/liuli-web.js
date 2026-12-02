// Auto-packaged from host/web/canvas.mjs for offline file:// + HTTP use.
(function () {
"use strict";
// ES module shipped with the matching liuli-web crate. Each mount owns a Wasm instance.
const mounted = new WeakSet();
const pointer = { down: 1, move: 2, up: 3, cancel: 4, hover: 5, wheel: 24, compositionDown: 28 };
const keys = new Map([
  ["ArrowLeft", 8], ["ArrowRight", 9], ["ArrowUp", 10], ["ArrowDown", 11],
  ["Enter", 12], [" ", 12], ["Escape", 13], ["Backspace", 13],
  ["+", 14], ["=", 14], ["-", 14], ["_", 14],
]);
const textEvents = new Map([
  ["compose", 15], ["commit", 16], ["cancel", 17], ["backspace", 18], ["left", 19], ["right", 20],
]);

async function moduleFor(source, signal) {
  if (source instanceof WebAssembly.Module) return source;
  if (typeof source === "string" || source instanceof URL) {
    const response = await fetch(source, { signal });
    if (!response.ok) throw new Error(`fetch Wasm: ${response.status}`);
    source = await response.arrayBuffer();
  }
  return WebAssembly.compile(source);
}

// Canvas backing dimensions are the logical viewport. CSS may scale it independently.
function position(canvas, e) {
  const box = canvas.getBoundingClientRect();
  const style = canvas.ownerDocument.defaultView.getComputedStyle(canvas);
  const sx = box.width / canvas.offsetWidth, sy = box.height / canvas.offsetHeight;
  const left = parseFloat(style.paddingLeft), top = parseFloat(style.paddingTop);
  const w = canvas.clientWidth - left - parseFloat(style.paddingRight);
  const h = canvas.clientHeight - top - parseFloat(style.paddingBottom);
  if (!(sx * w > 0 && sy * h > 0)) return null;
  return [
    Math.floor(((e.clientX - box.left) / sx - canvas.clientLeft - left) * canvas.width / w),
    Math.floor(((e.clientY - box.top) / sy - canvas.clientTop - top) * canvas.height / h),
  ];
}

function framebuffer(ctx, w, h) {
  const image = ctx.createImageData(w, h);
  const dirty = [];
  return {
    band(memory, x, y, width, height, ptr) {
      if (x < 0 || y < 0 || width <= 0 || height <= 0 || x + width > w || y + height > h) {
        throw new RangeError("display band outside Canvas viewport");
      }
      // Linear memory can grow between bands. Never retain a view across Wasm calls.
      const src = new Uint16Array(memory.buffer, ptr >>> 0, width * height);
      let i = 0;
      for (let row = y; row < y + height; row++) {
        let out = (row * w + x) * 4;
        for (let col = 0; col < width; col++) {
          const p = src[i++], r = p >>> 11, g = (p >>> 5) & 63, b = p & 31;
          image.data[out++] = (r << 3) | (r >>> 2);
          image.data[out++] = (g << 2) | (g >>> 4);
          image.data[out++] = (b << 3) | (b >>> 2);
          image.data[out++] = 255;
        }
      }
      const last = dirty.at(-1);
      if (last && last.x === x && last.w === width && last.y + last.h === y) last.h += height;
      else dirty.push({ x, y, w: width, h: height });
    },
    restore() { ctx.putImageData(image, 0, 0); },
    commit() {
      for (const r of dirty) ctx.putImageData(image, 0, 0, r.x, r.y, r.w, r.h);
      dirty.length = 0;
    },
  };
}

/** Mount a Wasm module, bytes or URL. Supply logical width/height or set the
 * canvas backing dimensions first. now() is a monotonic millisecond clock.
 * Call dispose() when removing the canvas or pass an AbortSignal.
 * text() accepts compose, commit, cancel, backspace, left and right edits.
 */
async function mount(canvas, source, options = {}) {
  if (mounted.has(canvas)) throw new Error("Canvas already mounted");
  const { width = canvas.width, height = canvas.height, now = () => performance.now() } = options;
  for (const n of [width, height]) {
    if (!Number.isSafeInteger(n) || n <= 0 || n > 0x7fffffff) throw new RangeError("invalid viewport");
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D unavailable");
  const win = canvas.ownerDocument.defaultView;
  const events = new AbortController();
  const contacts = new Map();
  const ids = new Set();
  const oldTab = canvas.getAttribute("tabindex");
  const oldTouch = canvas.style.touchAction;
  const oldRendering = canvas.style.imageRendering;
  const heldKeys = new Map();
  let wasm, screen, origin, pendingText, message, imeEl = null, composing = false;
  let pendingCommit = null;
  let outsideMouseDown = null;
  let wheelAccX = 0, wheelAccY = 0;
  let frame = null, timer = null, closed = false;

  function unschedule() {
    if (frame !== null) win.cancelAnimationFrame(frame);
    if (timer !== null) win.clearTimeout(timer);
    frame = timer = null;
  }
  function release(id) {
    if (canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
  }
  function emitText(kind, value = "") {
    if (!textEvents.has(kind)) throw new TypeError("unknown text edit");
    pendingText = new TextEncoder().encode(value);
    try { step(textEvents.get(kind), pendingText.length); }
    finally { pendingText = null; }
  }
  function commitComposition() {
    if (!pendingCommit) return;
    const { text } = pendingCommit;
    pendingCommit = null;
    emitText("commit", text);
  }
  function cancelComposition() {
    outsideMouseDown = null;
    if (!composing && !pendingCommit) return;
    composing = false;
    pendingCommit = null;
    imeEl.value = "";
    emitText("cancel");
  }
  function syncIme() {
    if (!wasm || closed) return;
    const flags = wasm.liuli_web_ime_state?.(0) ?? 0;
    const acceptsText = (flags & 1) !== 0;
    const doc = canvas.ownerDocument;
    if (!acceptsText) {
      if (imeEl) {
        composing = false;
        pendingCommit = outsideMouseDown = null;
        imeEl.value = "";
        if (doc.activeElement === imeEl) canvas.focus({ preventScroll: true });
      }
      return;
    }
    if (!doc?.body) return;
    if (!imeEl) {
      imeEl = doc.createElement("textarea");
      imeEl.setAttribute("aria-hidden", "true");
      imeEl.tabIndex = -1;
      Object.assign(imeEl.style, {
        position: "fixed", left: "0px", top: "0px", width: "1px", height: "1px",
        opacity: "0", pointerEvents: "none", border: "0", padding: "0",
      });
      doc.body.append(imeEl);
      // A browser-default mouse focus change can run a microtask between compositionend
      // and blur. An outside press that keeps focus must still allow normal confirmation.
      listen(doc, "mousedown", e => {
        if (composing && e.button === 0 && !e.composedPath().includes(canvas)) outsideMouseDown = e;
      }, { capture: true });
      listen(win, "mouseup", () => {
        if (outsideMouseDown) {
          outsideMouseDown = null;
          commitComposition();
        }
      }, { capture: true });
      listen(imeEl, "compositionstart", () => {
        commitComposition();
        outsideMouseDown = null;
        composing = true;
      });
      listen(imeEl, "compositionupdate", e => {
        if (composing) emitText("compose", e.data || "");
      });
      listen(imeEl, "compositionend", e => {
        if (!composing) { imeEl.value = ""; return; }
        composing = false;
        if (e.data) {
          const pending = { text: e.data };
          pendingCommit = pending;
          // Synchronous focus() finishes its blur before this checkpoint. An independent
          // confirmation must be delivered before the browser handles the next input.
          win.queueMicrotask(guarded(() => {
            if (pending === pendingCommit && (!outsideMouseDown || outsideMouseDown.defaultPrevented)) {
              commitComposition();
            }
          }));
        } else {
          emitText("cancel");
        }
        imeEl.value = "";
      });
      listen(imeEl, "input", e => {
        if (composing || e.isComposing || e.inputType === "insertFromComposition") return;
        if (imeEl.value) {
          commitComposition();
          emitText("commit", imeEl.value);
        }
        imeEl.value = "";
      });
      listen(imeEl, "keydown", e => {
        if (composing || e.isComposing) return;
        commitComposition();
        const op = { Backspace: "backspace", ArrowLeft: "left", ArrowRight: "right" }[e.key];
        if (op) { e.preventDefault(); emitText(op); return; }
        const flags = wasm?.liuli_web_ime_state?.(0) ?? 0;
        if (
          e.key === "Escape"
          || e.key === "Tab"
          || e.key === "ArrowUp"
          || e.key === "ArrowDown"
          || (e.key === "Enter" && (flags & 4) === 0)
        ) {
          key(e);
        }
      });
      listen(imeEl, "keyup", keyUp);
      listen(imeEl, "blur", e => {
        if (e.relatedTarget !== canvas) cancelAll();
        else cancelComposition();
      });
    }
    const r = canvas.getBoundingClientRect();
    const ix = wasm.liuli_web_ime_state?.(1) ?? 0;
    const iy = wasm.liuli_web_ime_state?.(2) ?? 0;
    const iw = wasm.liuli_web_ime_state?.(3) ?? 0;
    const ih = wasm.liuli_web_ime_state?.(4) ?? 0;
    const left = Number.isFinite(iw) && iw > 0 && r.width > 0 ? r.left + (ix * r.width) / canvas.width : r.left;
    const top = Number.isFinite(ih) && ih > 0 && r.height > 0 ? r.top + (iy * r.height) / canvas.height : r.top;
    const width = Number.isFinite(iw) && iw > 0 && r.width > 0 ? (iw * r.width) / canvas.width : 1;
    const height = Number.isFinite(ih) && ih > 0 && r.height > 0 ? (ih * r.height) / canvas.height : 1;
    imeEl.style.left = `${Math.round(left)}px`;
    imeEl.style.top = `${Math.round(top)}px`;
    imeEl.style.width = `${Math.max(1, Math.round(width))}px`;
    imeEl.style.height = `${Math.max(1, Math.round(height))}px`;
    if (doc.activeElement === canvas || doc.activeElement === imeEl) {
      imeEl.focus({ preventScroll: true });
    }
  }
  function stop(dropInstance) {
    if (closed) return;
    closed = true;
    pendingCommit = outsideMouseDown = null;
    events.abort();
    unschedule();
    heldKeys.clear();
    for (const id of contacts.keys()) release(id);
    contacts.clear();
    ids.clear();
    if (imeEl) {
      imeEl.remove();
      imeEl = null;
    }
    if (oldTab === null) canvas.removeAttribute("tabindex");
    else canvas.setAttribute("tabindex", oldTab);
    canvas.style.touchAction = oldTouch;
    canvas.style.imageRendering = oldRendering;
    mounted.delete(canvas);
    try { if (dropInstance) wasm?.liuli_web_drop?.(); }
    finally { wasm = screen = pendingText = null; }
  }
  const dispose = () => stop(true);
  function guarded(fn) {
    return (...args) => {
      if (closed) return;
      try { fn(...args); }
      catch (error) {
        dispose();
        if (options.onError) options.onError(error);
        else throw error;
      }
    };
  }
  function step(kind = 0, value = 0, x = 0, y = 0) {
    if (closed) throw new Error("Canvas host disposed");
    const ms = kind === 21 ? 0 : Math.floor(now() - origin);
    let wake;
    try {
      wake = wasm.liuli_web_event(kind, value, x, y, ms);
      if (wake === -2) throw new Error(message);
      screen.commit();
      syncIme();
    } catch (error) {
      // Keep the last completed Canvas frame. A trapped Wasm instance may
      // still hold an active Rust borrow, so release it without re-entering it.
      stop(false);
      throw error;
    }
    unschedule();
    if (wake === -1 || canvas.ownerDocument.hidden) return;
    const delay = wake - Math.floor(now() - origin);
    if (delay <= 16) frame = win.requestAnimationFrame(onTick);
    else timer = win.setTimeout(onTick, Math.min(delay, 0x7fffffff));
  }
  const onTick = guarded(() => step());
  function forget(id) {
    const slot = contacts.get(id);
    contacts.delete(id);
    ids.delete(slot);
    return slot;
  }
  function cancel(id) {
    if (!contacts.has(id)) return;
    const slot = forget(id);
    release(id);
    step(pointer.cancel, slot);
  }
  function holdKey(down, keyId, source) {
    if (closed) throw new Error("Canvas host disposed");
    if (!Number.isInteger(keyId) || keyId < 0 || keyId > 2) throw new RangeError("invalid hold key");
    let owners = heldKeys.get(keyId);
    if (down) {
      if (owners) {
        owners.add(source);
      } else {
        heldKeys.set(keyId, new Set([source]));
        step(22, keyId);
      }
    } else if (owners?.delete(source) && owners.size === 0) {
      heldKeys.delete(keyId);
      step(23, keyId);
    }
  }
  function cancelAll() {
    heldKeys.clear();
    for (const id of contacts.keys()) {
      forget(id);
      release(id);
    }
    step(27);
    cancelComposition();
  }
  function contact(e) {
    const id = e.pointerId;
    if (e.type === "pointercancel" || e.type === "lostpointercapture") return cancel(id);
    const xy = position(canvas, e);
    if (!xy) return cancel(id);
    let slot = contacts.get(id);
    if (e.type === "pointerdown") {
      if (e.button !== 0 || slot !== undefined || contacts.size === 256) return;
      commitComposition();
      slot = Number.isInteger(id) && id >= 0 && id < 256 && !ids.has(id) ? id : 0;
      while (ids.has(slot)) slot++;
      contacts.set(id, slot);
      ids.add(slot);
      const compositionPress = composing && wasm.liuli_web_ime_state?.(5) === 1;
      if (compositionPress) {
        // The runtime delivers cancellation to the original editor. Ignore any late DOM end.
        composing = false;
        imeEl.value = "";
      } else {
        canvas.focus({ preventScroll: true });
      }
      // Synthetic replays have no browser capture target.
      try { canvas.setPointerCapture(id); } catch (e) { if (e.name !== "NotFoundError") throw e; }
      step(compositionPress ? pointer.compositionDown : pointer.down, slot, ...xy);
      if (compositionPress) canvas.focus({ preventScroll: true });
    } else if (slot !== undefined) {
      if (e.type === "pointerup") {
        forget(id);
        release(id);
        step(pointer.up, slot, ...xy);
      } else {
        step(pointer.move, slot, ...xy);
      }
    } else if (!contacts.size && e.type === "pointermove" && e.pointerType !== "touch") {
      step(pointer.hover, 0, ...xy);
    }
  }
  function key(e) {
    if (e.ctrlKey || e.metaKey || e.altKey || e.isComposing) return;
    const kind = e.key === "Tab" ? (e.shiftKey ? 6 : 7) : keys.get(e.key);
    if (kind === undefined) return;
    e.preventDefault();
    if (kind === 12) {
      const flags = wasm.liuli_web_ime_state?.(0) ?? 0;
      if ((flags & 2) !== 0) {
        if (!e.repeat) holdKey(true, 0, e.key);
        return;
      }
      if (e.repeat) return;
      step(12, 1);
      return;
    }
    if (e.repeat && kind === 13) return;
    step(kind, (e.key === "-" || e.key === "_") ? -1 : 1);
  }
  function keyUp(e) {
    if (e.key === "Enter" || e.key === " ") holdKey(false, 0, e.key);
  }
  function listen(target, type, fn, extra = {}) {
    target.addEventListener(type, guarded(fn), { signal: events.signal, ...extra });
  }
  mounted.add(canvas);
  try {
    options.signal?.throwIfAborted();
    options.signal?.addEventListener("abort", dispose, { once: true, signal: events.signal });
    const module = await moduleFor(source, options.signal);
    options.signal?.throwIfAborted();
    const imports = {
      ...options.imports,
      liuli_web: {
        band: (...args) => screen.band(wasm.memory, ...args),
        report: (ptr, len) => { message = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, ptr >>> 0, len)); },
        copy_text: (ptr, len) => {
          if (len !== pendingText.length) throw new Error("text length mismatch");
          new Uint8Array(wasm.memory.buffer, ptr >>> 0, len).set(pendingText);
        },
      },
    };
    wasm = new WebAssembly.Instance(module, imports).exports;
    if (typeof wasm.liuli_web_mount_v1 !== "function") throw new Error("expected liuli-web ABI v1");
    if (!wasm.liuli_web_mount_v1(width, height)) throw new Error(message);
    canvas.width = width;
    canvas.height = height;
    screen = framebuffer(ctx, width, height);
    if (oldTab === null) canvas.tabIndex = 0;
    canvas.style.touchAction = "none";
    canvas.style.imageRendering = "pixelated";
    origin = now();
    step(21);
    for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel", "lostpointercapture"]) {
      listen(canvas, name, contact);
    }
    listen(canvas, "pointerleave", e => {
      if (!contacts.size && e.pointerType !== "touch") step(pointer.hover, 0, -1, -1);
    });
    listen(canvas, "wheel", e => {
      e.preventDefault();
      const xy = position(canvas, e);
      if (!xy) return;
      const scale = e.deltaMode === 1 ? 16 : (e.deltaMode === 2 ? 160 : 1);
      wheelAccX += e.deltaX * scale;
      wheelAccY += e.deltaY * scale;
      const stepX = Math.trunc(wheelAccX / 16);
      const stepY = Math.trunc(wheelAccY / 16);
      wheelAccX -= stepX * 16;
      wheelAccY -= stepY * 16;
      const dx = Math.max(-32768, Math.min(32767, stepX));
      const dy = Math.max(-32768, Math.min(32767, stepY));
      if (dx !== 0 || dy !== 0) {
        if (typeof wasm?.liuli_web_ime_state === "function") {
          step(pointer.wheel, (dx << 16) | (dy & 0xffff), ...xy);
        } else if (dy !== 0) {
          step(14, dy < 0 ? 1 : -1);
        }
      }
    }, { passive: false });
    listen(canvas, "focus", syncIme);
    listen(canvas, "keydown", key);
    listen(canvas, "keyup", keyUp);
    listen(canvas, "contextrestored", () => screen.restore());
    listen(canvas, "blur", e => {
      if (imeEl && e.relatedTarget === imeEl) return;
      cancelAll();
    });
    listen(win, "blur", cancelAll);
    listen(canvas.ownerDocument, "visibilitychange", () => {
      if (canvas.ownerDocument.hidden) { cancelAll(); unschedule(); }
      else step();
    });
    return {
      tick: () => step(),
      text(kind, value) {
        commitComposition();
        emitText(kind, value);
      },
      resize(newW, newH) {
        if (closed) throw new Error("Canvas host disposed");
        for (const n of [newW, newH]) {
          if (!Number.isSafeInteger(n) || n <= 0 || n > 0x7fffffff) throw new RangeError("invalid viewport");
        }
        if (newW === canvas.width && newH === canvas.height) return;
        canvas.width = newW;
        canvas.height = newH;
        screen = framebuffer(ctx, newW, newH);
        step(25, 0, newW, newH);
      },
      holdKey(down, keyId = 0) {
        holdKey(down, keyId, "api");
      },
      dispose,
    };
  } catch (error) {
    dispose();
    throw error;
  }
}

window.LiuliWeb = { mount: mount };
})();
