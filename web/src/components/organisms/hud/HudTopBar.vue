<script setup>
import HudTopBars from "../../molecules/HudTopBars.vue";

defineProps({
  player: { type: Object, required: true },
  labels: { type: Object, default: () => ({}) },
  tabs: { type: Array, default: () => [] }, // [id,label,blink][]
  openPanel: { type: String, default: null },
  fullscreen: { type: Boolean, default: false },
  fullscreenLabel: { type: String, default: "Fullscreen" },
  menuLabel: { type: String, default: "Menu" },
  settings: { type: Object, default: () => ({}) },
  collapsed: { type: Boolean, default: false },
});
defineEmits(["toggle-panel", "toggle-fullscreen", "open-menu", "toggle-collapse"]);
</script>

<template>
  <div class="dom-hud-top">
    <HudTopBars :player="player" :labels="labels" />

    <div class="dom-hud-toggle-wrap" style="pointer-events: auto">
      <button
        type="button"
        class="dom-hud-btn dom-hud-toggle-btn"
        :title="collapsed ? 'Show HUD buttons' : 'Hide HUD buttons'"
        :aria-label="collapsed ? 'Show HUD buttons' : 'Hide HUD buttons'"
        :aria-pressed="collapsed ? 'true' : 'false'"
        @click.prevent.stop="$emit('toggle-collapse')"
      >{{ collapsed ? '▾' : '▴' }}</button>
    </div>

    <div class="dom-hud-tabs" :class="{ 'is-collapsed': collapsed }">
      <button
        v-for="[id, label, blink] in tabs"
        :key="id"
        type="button"
        class="dom-hud-tab"
        :class="{ active: openPanel === id, blink }"
        @click.prevent.stop="$emit('toggle-panel', id)"
      >{{ label }}</button>
    </div>

    <div class="dom-hud-actions" style="pointer-events: auto">
      <button
        type="button"
        class="dom-hud-btn dom-hud-fullscreen-btn"
        :class="{ 'is-collapsed': collapsed }"
        :data-lang="settings?.language || 'en'"
        :title="fullscreenLabel"
        :aria-pressed="fullscreen ? 'true' : 'false'"
        @click.prevent.stop="$emit('toggle-fullscreen')"
      >{{ fullscreenLabel }}</button>
      <button
        type="button"
        class="dom-hud-btn dom-hud-menu-btn"
        @click.prevent.stop="$emit('open-menu')"
      >{{ menuLabel }}</button>
    </div>
  </div>
</template>
