// Auto-packaged from host/web/canvas.mjs for offline file:// + HTTP use.
(function () {
"use strict";
// ES module shipped with the matching liuli-web crate. Each mount owns a Wasm instance.
const mounted = new WeakSet();
const pointer = { down: 1, move: 2, up: 3, cancel: 4, hover: 5 };
const keys = new Map([
  ["ArrowLeft", 8], ["ArrowRight", 9], ["ArrowUp", 10], ["ArrowDown", 11],
  ["Enter", 12], [" ", 12], ["Escape", 13], ["+", 14], ["-", 14],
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
  const oldTab = canvas.getAttribute("tabindex"), oldTouch = canvas.style.touchAction;
  let wasm, screen, origin, pendingText, message;
  let frame = null, timer = null, closed = false;

  function unschedule() {
    if (frame !== null) win.cancelAnimationFrame(frame);
    if (timer !== null) win.clearTimeout(timer);
    frame = timer = null;
  }
  function release(id) {
    if (canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
  }
  function stop(dropInstance) {
    if (closed) return;
    closed = true;
    events.abort();
    unschedule();
    for (const id of contacts.keys()) release(id);
    contacts.clear();
    ids.clear();
    if (oldTab === null) canvas.removeAttribute("tabindex");
    else canvas.setAttribute("tabindex", oldTab);
    canvas.style.touchAction = oldTouch;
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
  function cancelAll() {
    for (const id of contacts.keys()) cancel(id);
  }
  function contact(e) {
    const id = e.pointerId;
    if (e.type === "pointercancel" || e.type === "lostpointercapture") return cancel(id);
    const xy = position(canvas, e);
    if (!xy) return cancel(id);
    let slot = contacts.get(id);
    if (e.type === "pointerdown") {
      if (e.button !== 0 || slot !== undefined || contacts.size === 256) return;
      slot = Number.isInteger(id) && id >= 0 && id < 256 && !ids.has(id) ? id : 0;
      while (ids.has(slot)) slot++;
      contacts.set(id, slot);
      ids.add(slot);
      canvas.focus({ preventScroll: true });
      // Synthetic replays have no browser capture target.
      try { canvas.setPointerCapture(id); } catch (e) { if (e.name !== "NotFoundError") throw e; }
      step(pointer.down, slot, ...xy);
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
    if (e.repeat && (kind === 12 || kind === 13)) return;
    step(kind, e.key === "-" ? -1 : 1);
  }
  function listen(target, type, fn) {
    target.addEventListener(type, guarded(fn), { signal: events.signal });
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
    origin = now();
    step(21);
    for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel", "lostpointercapture"]) {
      listen(canvas, name, contact);
    }
    listen(canvas, "pointerleave", e => {
      if (!contacts.size && e.pointerType !== "touch") step(pointer.hover, 0, -1, -1);
    });
    listen(canvas, "keydown", key);
    listen(canvas, "contextrestored", () => screen.restore());
    listen(canvas, "blur", cancelAll);
    listen(win, "blur", cancelAll);
    listen(canvas.ownerDocument, "visibilitychange", () => {
      if (canvas.ownerDocument.hidden) { cancelAll(); unschedule(); }
      else step();
    });
    return {
      tick: () => step(),
      text(kind, value = "") {
        if (!textEvents.has(kind)) throw new TypeError("unknown text edit");
        pendingText = new TextEncoder().encode(value);
        try { step(textEvents.get(kind), pendingText.length); }
        finally { pendingText = null; }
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
