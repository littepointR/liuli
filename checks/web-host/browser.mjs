import { mount } from "./tools/liuli-web.mjs";

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

async function testCompositionPress() {
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "width:61px;height:29px;padding:0;border:0;transform:none";
  const outside = document.createElement("button");
  document.body.append(canvas, outside);
  let ms = 0;
  const host = await mount(canvas, "./editor.wasm", { width: 61, height: 29, now: () => ++ms });
  const sample = (target = canvas) => target.getContext("2d").getImageData(60, 28, 1, 1).data.join(",");
  function press(x, target = canvas) {
    const box = target.getBoundingClientRect();
    for (const type of ["pointerdown", "pointerup"]) {
      target.dispatchEvent(new PointerEvent(type, {
        pointerType: "touch", pointerId: 1, button: 0, clientX: box.left + x, clientY: box.top + 3,
      }));
    }
  }
  function compose() {
    const input = document.activeElement;
    assert(input?.tagName === "TEXTAREA", "missing IME focus");
    input.dispatchEvent(new CompositionEvent("compositionstart"));
    input.dispatchEvent(new CompositionEvent("compositionupdate", { data: "输入" }));
    assert(sample() === "255,0,0,255", "composition did not reach the focused editor");
    return input;
  }
  try {
    press(3);
    const input = compose();
    press(3);
    assert(sample() === "0,255,255,255", "same editor lost preedit before its pointer down");
    input.dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
    assert(sample() === "0,255,255,255", "late composition end inserted text after a press");
    compose();
    press(11);
    assert(sample() === "255,0,255,255", "second editor saw the first editor's composition");
    press(3);
    compose();
    press(19);
    assert(sample() === "255,255,255,255", "non-text control received its press before cancellation");
    assert(document.activeElement === canvas, "non-text control retained IME focus");
    press(3);
    compose();
    outside.focus();
    assert(sample() === "0,0,255,255", "external blur left the original preedit active");
    input.dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
    assert(sample() === "0,0,255,255", "external blur accepted a stale composition end");

    const second = canvas.cloneNode();
    document.body.append(second);
    const secondHost = await mount(second, "./editor.wasm", { width: 61, height: 29, now: () => ++ms });
    try {
      // Chromium ends its native preedit with text during a focus transfer, before blur.
      for (const leave of [() => outside.focus(), () => press(3, second)]) {
        press(3);
        compose().dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
        leave();
        await new Promise(resolve => setTimeout(resolve, 0));
        assert(sample() === "0,0,255,255", "focus transfer committed the original preedit");
        assert(sample(second) === "0,0,0,255", "the second mount received the first mount's text");
      }
      const mouse = type => outside.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true }));
      const clickOutside = () => { mouse("mousedown"); outside.focus(); mouse("mouseup"); };
      for (const leave of [clickOutside, () => outside.focus(), () => press(3, second)]) {
        press(3);
        compose().dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
        // A confirmed edit precedes the next browser input even when no timer ran between them.
        await Promise.resolve();
        leave();
        assert(sample() === "0,255,0,255", "immediate focus change lost the confirmed text");
        assert(sample(second) === "0,0,0,255", "another mount received the confirmed text");
      }
      press(3);
      const active = compose();
      mouse("mousedown");
      active.dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
      await Promise.resolve();
      outside.focus();
      mouse("mouseup");
      assert(sample() === "0,0,255,255", "outside mouse focus committed an active preedit");
      press(3);
      const retained = compose();
      outside.addEventListener("mousedown", e => e.preventDefault(), { once: true });
      mouse("mousedown");
      retained.dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
      await Promise.resolve();
      assert(sample() === "0,255,0,255", "a prevented focus change blocked confirmation");
      mouse("mouseup");
      press(3);
      compose().dispatchEvent(new CompositionEvent("compositionend", { data: "é🙂" }));
      host.text("cancel");
      await new Promise(resolve => setTimeout(resolve, 0));
      assert(sample() === "0,0,255,255", "a pending confirmation overtook the next text edit");
    } finally {
      secondHost.dispose();
      second.remove();
    }
  } finally {
    host.dispose();
    canvas.remove();
    outside.remove();
  }
}

async function testReplacedEditor() {
  const module = await WebAssembly.compileStreaming(fetch("./owner.wasm"));
  for (const [layout, action, tickFirst] of [
    ["swap", "confirm", true], ["reuse", "confirm", true], ["remove", "confirm", true],
    ["swap", "blur", true], ["swap", "press", true], ["swap", "press", false],
    ["reuse", "confirm", false], ["swap", "new edit", true], ["reuse", "API", true],
    ["kind", "confirm", true], ["kind", "new edit", true], ["modal", "API", true],
  ]) {
    const canvas = document.createElement("canvas");
    const outside = document.createElement("button");
    canvas.style.cssText = "width:61px;height:29px;padding:0;border:0;transform:none";
    document.body.append(canvas, outside);
    let ms = 0;
    const host = await mount(canvas, module, { width: 61, height: 29, now: () => ms });
    const pixels = () => canvas.getContext("2d").getImageData(0, 0, 61, 29).data;
    const press = () => {
      const rect = canvas.getBoundingClientRect();
      for (const type of ["pointerdown", "pointerup"]) {
        canvas.dispatchEvent(new PointerEvent(type, {
          pointerType: "touch", pointerId: 1, button: 0, clientX: rect.left + 3, clientY: rect.top + 3,
        }));
      }
    };
    const composition = (el, type, data) => el.dispatchEvent(new CompositionEvent(type, { data }));
    try {
      press();
      const old = document.activeElement;
      if (action === "API") {
        host.text("compose", layout);
      } else {
        composition(old, "compositionstart", "");
        composition(old, "compositionupdate", layout);
      }
      ms = 150;
      if (tickFirst) host.tick();
      if (action === "press" || action === "new edit") press();
      if (action === "API") host.text("commit", "old");
      if (action === "blur") outside.focus();
      if (action === "confirm") composition(old, "compositionend", "old");
      await Promise.resolve();
      const suffix = layout + " " + action + " tickFirst=" + tickFirst;
      assert(pixels().slice(-4).join(",") === "255,255,255,255", "stale editor changed replacement: " + suffix);
      if (action === "API") {
        host.text("commit", "new");
        assert(pixels().slice(-4).join(",") === "0,255,0,255", "fresh public commit did not reach B");
      }
      if (action === "new edit") {
        const fresh = document.activeElement;
        assert(fresh !== old && fresh.tagName === "TEXTAREA", "new editor needs an independent input");
        composition(fresh, "compositionstart", "");
        const before = pixels();
        composition(old, "compositionupdate", "old");
        composition(old, "compositionend", "old");
        old.value = "old";
        old.dispatchEvent(new InputEvent("input", { inputType: "insertText", data: "old" }));
        await Promise.resolve();
        assert(pixels().every((b, i) => b === before[i]), "detached IME changed the frame");
        composition(fresh, "compositionend", "new");
        await Promise.resolve();
        assert(pixels().slice(-4).join(",") === "0,255,0,255", "new editor lost its own confirmation");
      }
    } finally {
      host.dispose();
      canvas.remove();
      outside.remove();
    }
  }
}

async function test() {
  const canvas = document.querySelector("canvas");
  const w = canvas.width, h = canvas.height;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  const expected = new Uint8Array(await (await fetch("./frames.rgba")).arrayBuffer());
  const trace = (await (await fetch("./events.trace")).text()).trim().split(/\r?\n/).slice(1);
  const module = await WebAssembly.compileStreaming(fetch("./web-alarms/build/wasm32-unknown-unknown/release/web_alarms.wasm"));
  const frameBytes = w * h * 4;
  assert(expected.length === (1 + trace.length) * frameBytes, "wrong number of reference frames");
  let frame = 0;
  function compare(canvas, index) {
    const actual = canvas.getContext("2d").getImageData(0, 0, w, h).data;
    const start = index * frameBytes;
    const bad = actual.findIndex((b, i) => b !== expected[start + i]);
    assert(bad < 0, `frame ${index}, byte ${bad}, actual ${actual[bad]}, expected ${expected[start+bad]}`);
  }

  function sendPointer(target, type, id, x, y) {
    const rect = target.getBoundingClientRect();
    target.dispatchEvent(new PointerEvent(type, {
      pointerId: id, pointerType: "touch", button: 0,
      clientX: rect.left + (target.clientLeft + 4 + (x + 0.5) * 1.5) * rect.width / target.offsetWidth,
      clientY: rect.top + (target.clientTop + 4 + (y + 0.5) * 1.5) * rect.height / target.offsetHeight,
    }));
  }

  // Load the exact HTML entry point shipped to consumers and compare its first paint.
  const iframe = document.createElement("iframe");
  iframe.src = "./web-alarms/";
  const loaded = new Promise(resolve => iframe.addEventListener("load", resolve, { once: true }));
  document.body.append(iframe);
  await loaded;
  const published = iframe.contentDocument.querySelector("canvas");
  for (let i = 0; i < 200 && !published.hasAttribute("tabindex"); i++) {
    await new Promise(resolve => setTimeout(resolve, 25));
  }
  compare(published, 0);
  iframe.remove();

  await testCompositionPress();
  await testReplacedEditor();
  // Drive the browser's own scheduled callbacks at trace times. OnEvent must
  // leave neither a frame nor a timeout pending.
  const pending = new Map();
  let sequence = 0;
  window.requestAnimationFrame = fn => { pending.set(++sequence, fn); return sequence; };
  window.setTimeout = fn => { pending.set(++sequence, fn); return sequence; };
  window.clearTimeout = window.cancelAnimationFrame = id => pending.delete(id);
  let ms = 0;
  const host = await mount(canvas, module, { now: () => ms });
  compare(canvas, frame);
  const other = document.createElement("canvas");
  document.body.append(other);
  const second = await mount(other, module, { width: w, height: h, now: () => ms });
  compare(other, 0);

  let writes = 0;
  const put = ctx.putImageData.bind(ctx);
  ctx.putImageData = (...args) => { writes++; return put(...args); };
  for (const line of trace) {
    const [t, form] = line.split(" ");
    ms = Number(t);
    if (form === "tick") {
      assert(pending.size === 1, "held pointer must request a wakeup; idle canvas must sleep");
      const [[id, wake]] = pending;
      pending.delete(id);
      wake(ms);
    } else {
      const p = new URLSearchParams(form);
      const kind = p.get("kind");
      const key = { next: "Tab", activate: "Enter", back: "Escape" }[kind];
      if (kind === "key_down") {
        canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", cancelable: true }));
      } else if (kind === "cancel_all") {
        canvas.dispatchEvent(new FocusEvent("blur"));
        canvas.dispatchEvent(new KeyboardEvent("keyup", { key: "Enter", cancelable: true }));
      } else if (key) {
        canvas.dispatchEvent(new KeyboardEvent("keydown", { key, cancelable: true }));
        if (key === "Enter") {
          canvas.dispatchEvent(new KeyboardEvent("keyup", { key, cancelable: true }));
        }
      } else {
        const largeId = ms >= 800 ? 512 : 0;
        // Two active identifiers with identical low eight bits must stay distinct.
        const id = largeId ? largeId + 256 * Number(p.get("v")) : Number(p.get("v"));
        const x = Number(p.get("x")), y = Number(p.get("y"));
        const type = kind === "cancel" ? "lostpointercapture" : "pointer" + kind;
        sendPointer(canvas, type, id, x, y);
      }
    }
    compare(canvas, ++frame);
  }
  compare(other, 0);
  // A physical key and a product's own hold button share one logical Activate.
  other.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
  const otherCtx = other.getContext("2d");
  const baseline = otherCtx.getImageData(0, 0, w, h).data;
  second.holdKey(true);
  other.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
  other.dispatchEvent(new KeyboardEvent("keyup", { key: "Enter" }));
  other.dispatchEvent(new FocusEvent("blur"));
  ms += 1500;
  second.tick();
  second.holdKey(false);
  const afterCancel = otherCtx.getImageData(0, 0, w, h).data;
  assert(afterCancel.every((v, i) => v === baseline[i]), "cancelled API hold activated an alarm");
  assert(writes > 0, "no incremental Canvas draws");
  second.dispose();
  host.dispose();
  assert(pending.size === 0, "wakeups survived disposal");
  assert(!canvas.hasAttribute("tabindex") && canvas.style.touchAction === "", "mount changed page after disposal");
  async function mixedHold(cancelAt) {
    let now = 0;
    const testCanvas = document.createElement("canvas");
    document.body.append(testCanvas);
    const testHost = await mount(testCanvas, module, { width: w, height: h, now: () => now });
    testCanvas.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
    now = 10;
    testHost.holdKey(true);
    now = 15;
    sendPointer(testCanvas, "pointerdown", 5, 110, 78);
    now = cancelAt;
    testCanvas.dispatchEvent(new FocusEvent("blur"));
    now += 1;
    sendPointer(testCanvas, "pointerup", 5, 110, 78);
    testHost.holdKey(false);
    now = 1400;
    testHost.tick();
    const pixels = testCanvas.getContext("2d").getImageData(0, 0, w, h).data;
    testHost.dispose();
    testCanvas.remove();
    return pixels;
  }
  const early = await mixedHold(20);
  const late = await mixedHold(900);
  assert(late.every((v, i) => v === early[i]), "blur fired a pending long press between two cancellations");
  const before = writes;
  canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
  assert(writes === before, "stale listener");
  const fresh = await mount(canvas, module);
  compare(canvas, 0);
  fresh.dispose();
  const signal = new AbortController();
  ms = 0;
  const editor = await mount(canvas, "./editor.wasm", { width: 61, height: 29, now: () => ms, signal: signal.signal });
  canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
  function sample() { return ctx.getImageData(60, 28, 1, 1).data.join(","); }
  for (const [kind, body, pixel] of [
    ["compose", "输入", "255,0,0,255"], ["commit", "é🙂", "0,255,0,255"], ["cancel", "", "0,0,255,255"],
  ]) {
    ++ms;
    editor.text(kind, body);
    assert(sample() === pixel, "UTF-8 edit failed: " + kind);
  }
  ms = 0;
  let failure;
  try { editor.tick(); } catch (e) { failure = e; }
  assert(failure?.message.includes("WentBackwards"), "missing engine error");
  assert(sample() === "0,0,255,255" && pending.size === 0, "failed frame changed Canvas");
  await mount(canvas, module, { width: w, height: h, signal: signal.signal });
  signal.abort();
  assert(!canvas.hasAttribute("tabindex") && pending.size === 0, "aborted mount still active");
  return `${frame+1} complete Canvas frames matched the desktop engine; independent mounts, UTF-8 edits, IME focus and pointer ordering, fault handling and disposal passed`;
}

let result;
try { result = { ok: true, message: await test() }; }
catch (e) { result = { ok: false, message: String(e.stack || e) }; }
await fetch("./result", { method: "POST", body: JSON.stringify(result) });
