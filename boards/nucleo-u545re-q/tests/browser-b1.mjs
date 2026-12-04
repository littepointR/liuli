// Replay physical pulses through the browser B1 DOM adapter and real WASM SingleButton runtime.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const wasmJs = readFileSync(new URL("../../../docs/site/assets/liuli-wasm.js", import.meta.url), "utf8");
const webJs = readFileSync(new URL("../../../docs/site/assets/liuli-web.js", import.meta.url), "utf8");
const demosJs = readFileSync(new URL("../../../docs/site/demos.js", import.meta.url), "utf8");

let now = 0;
let nextTimerId = 1;
const timers = new Map();

function makeCtx() {
  return {
    fillStyle: "",
    strokeStyle: "",
    lineWidth: 1,
    createImageData(w, h) {
      return { width: w, height: h, data: new Uint8ClampedArray(w * h * 4) };
    },
    putImageData() {},
    fillRect() {},
    clearRect() {},
    drawImage() {},
    strokeRect() {},
    save() {},
    restore() {},
    beginPath() {},
    rect() {},
    clip() {},
  };
}

function makeCanvas(doc) {
  const ctx = makeCtx();
  return {
    width: 128,
    height: 64,
    offsetWidth: 128,
    offsetHeight: 64,
    clientLeft: 0,
    clientTop: 0,
    clientWidth: 128,
    clientHeight: 64,
    style: {},
    tabIndex: 0,
    ownerDocument: doc,
    getAttribute() { return null; },
    setAttribute() {},
    removeAttribute() {},
    getBoundingClientRect() { return { left: 0, top: 0, width: 128, height: 64 }; },
    getContext() { return ctx; },
    addEventListener() {},
    focus() {},
    hasPointerCapture() { return false; },
    setPointerCapture() {},
    releasePointerCapture() {},
  };
}

const doc = {
  hidden: false,
  activeElement: null,
  documentElement: { getAttribute() { return null; } },
  body: null,
  defaultView: null,
  addEventListener() {},
  createElement() { return makeCanvas(doc); },
};

const sandbox = {
  document: doc,
  window: null,
  globalThis: null,
  addEventListener() {},
  performance: { now: () => now },
  setTimeout(fn, delay) {
    const id = nextTimerId++;
    timers.set(id, { fn, due: now + Math.max(0, delay) });
    return id;
  },
  clearTimeout(id) { timers.delete(id); },
  getComputedStyle() {
    return { paddingLeft: "0", paddingTop: "0", paddingRight: "0", paddingBottom: "0" };
  },
  atob(b64) { return Buffer.from(b64, "base64").toString("binary"); },
  AbortController,
  TextEncoder,
  TextDecoder,
  WebAssembly,
  Uint8Array,
  Uint16Array,
  Uint8ClampedArray,
  Map,
  Set,
  WeakSet,
  Promise,
  Error,
  RangeError,
  TypeError,
  Object,
  Math,
  Number,
  Array,
  String,
  Boolean,
  JSON,
  console,
};
sandbox.window = sandbox;
sandbox.globalThis = sandbox;
doc.defaultView = sandbox;

vm.runInNewContext(wasmJs, sandbox);
vm.runInNewContext(webJs, sandbox);
vm.runInNewContext(
  demosJs.replace(
    "  window.LIULI_PLAYGROUNDS =",
    "  window.__B1_TEST__ = { wireB1Button, activateStage, SCENES };\n  window.LIULI_PLAYGROUNDS =",
  ),
  sandbox,
);

const { wireB1Button, activateStage, SCENES } = sandbox.__B1_TEST__;

async function control() {
  now = 0;
  timers.clear();
  const listeners = new Map();
  const commands = [];
  const stage = {
    profileId: 4,
    sceneId: SCENES.MENU,
    hwCanvas: makeCanvas(doc),
    cmdQueue: [],
    replayQueue: [],
    mountSeq: 0,
    needsMount: true,
    host: null,
  };
  await activateStage(stage, false);
  const origPush = stage.cmdQueue.push.bind(stage.cmdQueue);
  stage.cmdQueue.push = (...items) => {
    for (const [id, arg] of items) commands.push([now, id, arg]);
    return origPush(...items);
  };
  wireB1Button({
    addEventListener: (name, fn) => listeners.set(name, fn),
    setPointerCapture() {},
  }, stage);

  function advance(end) {
    while (timers.size) {
      let nextId = null;
      let nextTimer = null;
      for (const [id, timer] of timers) {
        if (!nextTimer || timer.due < nextTimer.due) {
          nextId = id;
          nextTimer = timer;
        }
      }
      if (!nextTimer || nextTimer.due > end) break;
      timers.delete(nextId);
      now = Math.max(now, nextTimer.due);
      nextTimer.fn();
    }
    now = Math.max(now, end);
  }

  return {
    commands,
    advance,
    dispose() { stage.host?.dispose(); },
    emit(event, time, id = 1) {
      advance(time);
      listeners.get(event)({ button: 0, pointerId: id, timeStamp: time, preventDefault() {} });
    },
  };
}

for (const [duration, code] of [[20, null], [575, 0], [599, 0], [600, 2],
                                [1900, 2], [1999, 2], [2000, 3]]) {
  const b = await control();
  // Same 5-ms bounce pattern as the board's GPIO adapter regression.
  for (const t of [1, 2, 3, 4, 5]) b.emit(t % 2 ? "pointerdown" : "pointerup", t);
  for (const t of [1, 2, 3, 4, 5]) b.emit(t % 2 ? "pointerup" : "pointerdown", duration + t);
  b.advance(duration + 34);
  const pressed = code === null ? [] : [[35, 91, 1]];
  assert.deepEqual(b.commands, pressed, `early edge at ${duration} ms`);
  b.advance(duration + 35);
  await Promise.resolve();
  const released = code === null ? [] : [[duration + 35, 91, 0], [duration + 35, 92, code]];
  assert.deepEqual(b.commands, [...pressed, ...released], `release at ${duration} ms`);
  b.dispose();
}

const cancelled = await control();
cancelled.emit("pointerdown", 0);
cancelled.emit("pointerup", 31, 2);
cancelled.emit("pointercancel", 40);
cancelled.advance(600);
await Promise.resolve();
assert.deepEqual(cancelled.commands, [[30, 91, 1], [40, 91, 0]]);
cancelled.dispose();
console.log("U545 browser B1 passed debounce, hold boundaries, pointer ownership and cancellation via WASM SingleButton");
