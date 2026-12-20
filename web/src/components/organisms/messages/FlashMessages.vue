<script setup>
import { computed } from "vue";
import { overlayState } from "../../../state/overlayState.js";
import { dismissMessage, uiAction, UiAction, focusGameCanvas } from "../../../bridge/bridge.js";

const flash = computed(() => overlayState.value?.flash || []);

function doAction(msg, action) {
  const a = action?.action || "dismiss";
  if (a === "dismiss") {
    dismissMessage(msg.id);
    return;
  }
  if (a === "fullscreen") {
    const doc = document;
    const el = document.documentElement;
    const isFs = !!(doc.fullscreenElement || doc.webkitFullscreenElement);
    if (isFs) {
      (doc.exitFullscreen || doc.webkitExitFullscreen || (() => {})).call(doc);
    } else {
      (el.requestFullscreen || el.webkitRequestFullscreen || (() => {})).call(el);
    }
    dismissMessage(msg.id);
    return;
  }
  if (a === "request_landscape") {
    try {
      if (screen.orientation && screen.orientation.lock) {
        screen.orientation.lock("landscape").catch(() => {});
      }
    } catch (_) {}
    dismissMessage(msg.id);
    return;
  }
  if (a === "open_menu") {
    uiAction(UiAction.HudOpenMenu);
    dismissMessage(msg.id);
    return;
  }
  if (a === "open_controls" || a === "show_instructions") {
    uiAction(UiAction.MenuOpenControls);
    dismissMessage(msg.id);
    return;
  }
  if (a === "open_status") {
    try { window.dispatchEvent(new CustomEvent("enzoballz:open-hud-panel", { detail: { panel: "status" } })); } catch (_) {}
    dismissMessage(msg.id);
    return;
  }
  if (a === "enter_stage") {
    uiAction(UiAction.OverworldEnterStage);
    dismissMessage(msg.id);
    return;
  }
  if (a === "close_menu") {
    uiAction(UiAction.MenuResume);
    focusGameCanvas();
    dismissMessage(msg.id);
    return;
  }
  // Unknown action: just dismiss.
  dismissMessage(msg.id);
}
</script>

<template>
  <div class="flash-messages" aria-live="polite">
    <div v-for="msg in flash" :key="msg.id" class="flash-msg">
      <div class="flash-msg-body">
        <div v-if="msg.title" class="flash-msg-title">{{ msg.title }}</div>
        <div class="flash-msg-text">{{ msg.text }}</div>
      </div>
      <div class="flash-msg-actions">
        <button
          v-for="action in (msg.actions || [])"
          :key="action.id || action.action"
          type="button"
          class="flash-msg-btn"
          @click.prevent.stop="doAction(msg, action)"
        >{{ action.label }}</button>
        <button
          v-if="msg.dismissible"
          type="button"
          class="flash-msg-btn flash-msg-close"
          aria-label="Dismiss"
          @click.prevent.stop="dismissMessage(msg.id)"
        >✕</button>
      </div>
    </div>
  </div>
</template>
