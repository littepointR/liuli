// Replay physical pulses through the B1 control shipped in the offline site.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const bundle = readFileSync(new URL("../../../docs/site/demos.js", import.meta.url), "utf8");
const sandbox = {
  document: { documentElement: { getAttribute() {} }, addEventListener() {} },
  window: {},
  performance: { now: () => now },
  setTimeout(fn, delay) { pending = { fn, due: now + delay }; return 1; },
  clearTimeout() { pending = null; }
};
// Exercise the site's wiring, including the command numbers passed to the mono-page WASM.
vm.runInNewContext(bundle.replace("  window.LIULI_PLAYGROUNDS =", "  window.wire = wireB1Button;\n  window.LIULI_PLAYGROUNDS ="), sandbox);

let now, pending;
function control() {
  now = 0;
  pending = null;
  const listeners = new Map();
  const commands = [];
  const stage = { profileId: 4, sceneId: 0, cmdQueue: [], host: {
    tick() { for (const [id, arg] of stage.cmdQueue.splice(0)) commands.push([now, id, arg]); }
  } };
  sandbox.window.wire({
    addEventListener: (name, fn) => listeners.set(name, fn),
    setPointerCapture() {}
  }, stage);
  function advance(end) {
    while (pending && pending.due <= end) {
      const timer = pending;
      pending = null;
      now = timer.due;
      timer.fn();
    }
    now = end;
  }
  return {
    commands, advance,
    emit(event, time, id = 1) {
      advance(time);
      listeners.get(event)({ button: 0, pointerId: id, timeStamp: time });
    }
  };
}

for (const [duration, code] of [[20, null], [575, 0], [599, 0], [600, 2],
                                [1900, 2], [1999, 2], [2000, 3]]) {
  const b = control();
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
}
const cancelled = control();
cancelled.emit("pointerdown", 0);
cancelled.emit("pointerup", 31, 2);
cancelled.emit("pointercancel", 40);
cancelled.advance(600);
await Promise.resolve();
assert.deepEqual(cancelled.commands, [[30, 91, 1], [40, 91, 0]]);
console.log("U545 browser B1 passed debounce, hold boundaries, pointer ownership and cancellation");
