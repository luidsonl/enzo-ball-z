import { shallowRef } from "vue";
import { readOverlayStateJson } from "../bridge/bridge.js";

export const overlayState = shallowRef({ canvas_w: 1, canvas_h: 1, floating: [], conversations: [], flash: [] });
let lastJson = null;
let rafId = null;

export function pollOverlayState() {
  const json = readOverlayStateJson();
  if (!json || json === lastJson) return;
  try {
    overlayState.value = JSON.parse(json);
    lastJson = json;
  } catch {}
}

function loop() {
  pollOverlayState();
  rafId = requestAnimationFrame(loop);
}

export function startOverlayPolling() {
  if (rafId) return;
  rafId = requestAnimationFrame(loop);
}

export function stopOverlayPolling() {
  if (!rafId) return;
  cancelAnimationFrame(rafId);
  rafId = null;
}
