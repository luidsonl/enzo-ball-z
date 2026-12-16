<script setup>
import { computed } from "vue";
import { overlayState } from "../../../state/overlayState.js";

const floating = computed(() => overlayState.value?.floating || []);
const conversations = computed(() => overlayState.value?.conversations || []);
const cw = computed(() => Math.max(1, overlayState.value?.canvas_w || 1));
const ch = computed(() => Math.max(1, overlayState.value?.canvas_h || 1));

function posStyle(msg) {
  const x = (msg.x / cw.value) * 100;
  const y = (msg.y / ch.value) * 100;
  return { left: `${x}%`, top: `${y}%` };
}

function floatStyle(msg) {
  const t = Math.max(0, Math.min(1, (msg.age || 0) / Math.max(0.001, msg.ttl || 1)));
  const opacity = t > 0.75 ? (1 - t) / 0.25 : 1;
  return { ...posStyle(msg), opacity: String(Math.max(0, Math.min(1, opacity))) };
}

function convStyle(msg) {
  const t = Math.max(0, Math.min(1, (msg.age || 0) / Math.max(0.001, msg.ttl || 1)));
  const opacity = t > 0.85 ? (1 - t) / 0.15 : 1;
  return { ...posStyle(msg), opacity: String(Math.max(0, Math.min(1, opacity))) };
}
</script>

<template>
  <div class="world-messages-overlay" aria-hidden="true">
    <div
      v-for="msg in floating"
      :key="'f-' + msg.id"
      class="floating-msg"
      :class="`kind-${msg.kind || 'event'}`"
      :style="floatStyle(msg)"
    >
      <span class="floating-msg-text">{{ msg.text }}</span>
    </div>

    <div
      v-for="msg in conversations"
      :key="'c-' + msg.id"
      class="conversation-msg"
      :style="convStyle(msg)"
    >
      <div class="conversation-bubble">{{ msg.text }}</div>
    </div>
  </div>
</template>
