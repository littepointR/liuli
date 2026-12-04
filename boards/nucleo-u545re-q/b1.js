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
