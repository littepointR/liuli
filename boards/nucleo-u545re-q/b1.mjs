// DOM edges for the active-high B1 input. Edge times and debounce use the page's monotonic clock.
export function attachB1(btn, cfg, showPress, sendAction) {
  let owner = null;
  let stable = false;
  let edgeAt = null;
  let pressAt = 0;
  let timer = null;
  function settle(now) {
    if (edgeAt === null || now - edgeAt < cfg.debounce_ms) return;
    const at = edgeAt;
    edgeAt = null;
    const down = owner !== null;
    if (down === stable) return;
    stable = down;
    showPress(down);
    if (down) {
      pressAt = at;
    } else {
      const held = at - pressAt;
      const action = held < cfg.short_max_ms ? cfg.short_input :
        held < cfg.mid_max_ms ? cfg.mid_input : cfg.long_input;
      sendAction(action);
    }
  }
  function debounce() {
    const now = Math.floor(performance.now());
    settle(now);
    if (edgeAt !== null) timer = setTimeout(debounce, edgeAt + cfg.debounce_ms - now);
  }
  function edge(nextOwner, time) {
    const now = Math.floor(time);
    // A busy event loop can deliver an edge before the previous debounce timer runs.
    settle(now);
    owner = nextOwner;
    edgeAt = now;
    clearTimeout(timer);
    timer = setTimeout(debounce, Math.max(0, now + cfg.debounce_ms - Math.floor(performance.now())));
  }
  function cancel() {
    clearTimeout(timer);
    owner = edgeAt = null;
    if (stable) showPress(false);
    stable = false;
  }
  function start(input, time) {
    if (owner !== null) return false;
    edge(input, time);
    return true;
  }
  btn.addEventListener("pointerdown", e => {
    if (e.button === 0 && start(e.pointerId, e.timeStamp)) btn.setPointerCapture(e.pointerId);
  });
  btn.addEventListener("pointerup", e => { if (owner === e.pointerId) edge(null, e.timeStamp); });
  btn.addEventListener("pointercancel", e => { if (owner === e.pointerId) cancel(); });
  btn.addEventListener("lostpointercapture", e => { if (owner === e.pointerId) cancel(); });
  btn.addEventListener("keydown", e => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    if (!e.repeat) start(e.key, e.timeStamp);
  });
  btn.addEventListener("keyup", e => {
    if (owner !== e.key) return;
    e.preventDefault();
    edge(null, e.timeStamp);
  });
  btn.addEventListener("blur", () => { if (owner !== null) cancel(); });
  btn.addEventListener("click", e => {
    if (e.detail === 0 && owner === null && edgeAt === null) {
      sendAction(cfg.short_input);
    }
  });
}
