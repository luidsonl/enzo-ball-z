<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getCharacterPreviewImageData } from "../../bridge/bridge.js";

const props = defineProps({
  characterCode: { type: Number, default: 0 },
  width: { type: Number, default: 96 },
  height: { type: Number, default: 128 },
  pixelScale: { type: Number, default: 1.5 },
});

const canvasRef = ref(null);
let raf = 0;
let fallbackImage = null;
let fallbackKey = "";

function assetUrl(path) {
  const base = import.meta.env.BASE_URL || "/";
  return `${base.replace(/\/?$/, "/")}${path.replace(/^\//, "")}`;
}

function ensureFallback() {
  const name = Number(props.characterCode) === 1 ? "valentina" : "enzo";
  const next = assetUrl(`assets/entities/${name}/sheet.png`);
  if (fallbackImage && fallbackKey === next) return;
  fallbackKey = next;
  const img = new Image();
  img.decoding = "async";
  img.src = next;
  fallbackImage = img;
}

function drawFallback(ctx, canvas) {
  ensureFallback();
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  const groundY = Math.floor(canvas.height * 0.8);
  const sky = ctx.createLinearGradient(0, 0, 0, groundY);
  sky.addColorStop(0, "#5aaaff");
  sky.addColorStop(1, "#b9e1ff");
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, canvas.width, groundY);
  ctx.fillStyle = "#5caa50";
  ctx.fillRect(0, groundY, canvas.width, canvas.height - groundY);
  // ground line
  ctx.strokeStyle = "rgba(70, 120, 60, 0.9)";
  ctx.beginPath();
  ctx.moveTo(10, groundY + 0.5);
  ctx.lineTo(canvas.width - 10, groundY + 0.5);
  ctx.stroke();

  if (!fallbackImage || !fallbackImage.complete || !fallbackImage.naturalWidth) {
    ctx.fillStyle = "rgba(232, 236, 255, 0.7)";
    ctx.font = "10px sans-serif";
    ctx.textAlign = "center";
    ctx.fillText("...", canvas.width / 2, canvas.height / 2);
    return;
  }
  const frameW = 64;
  const frameH = 64;
  const frame = Math.floor((performance.now() / 400) % 2);
  const sx = frame * frameW;
  const sy = 0;
  const dw = frameW * props.pixelScale;
  const dh = frameH * props.pixelScale;
  const dx = Math.floor((canvas.width - dw) / 2);
  const dy = Math.floor((canvas.height - dh) / 2) + 8;
  ctx.drawImage(fallbackImage, sx, sy, frameW, frameH, dx, dy, dw, dh);
}

function hasVisiblePixels(imageData) {
  const d = imageData.data;
  for (let i = 3; i < d.length; i += 40) {
    if (d[i] > 8) return true;
  }
  return false;
}

function loop() {
  try {
    const canvas = canvasRef.value;
    if (canvas) {
      const ctx = canvas.getContext("2d");
      if (ctx) {
        let preview = null;
        try { preview = getCharacterPreviewImageData(); } catch (_) { preview = null; }
        if (preview && preview.width > 0 && preview.height > 0 && hasVisiblePixels(preview)) {
          // WASM preview already reflects in-game character/profile.
          if (canvas.width !== preview.width || canvas.height !== preview.height) {
            canvas.width = preview.width;
            canvas.height = preview.height;
          }
          ctx.imageSmoothingEnabled = false;
          ctx.putImageData(preview, 0, 0);
        } else {
          if (canvas.width !== props.width || canvas.height !== props.height) {
            canvas.width = props.width;
            canvas.height = props.height;
          }
          drawFallback(ctx, canvas);
        }
      }
    }
  } catch (_) {
    // Keep preview loop alive.
  }
  raf = requestAnimationFrame(loop);
}

onMounted(() => {
  loop();
});

onBeforeUnmount(() => {
  if (raf) cancelAnimationFrame(raf);
  raf = 0;
});
</script>

<template>
  <canvas
    ref="canvasRef"
    class="preview-canvas"
    :width="width"
    :height="height"
    aria-label="Character preview"
  />
</template>

<style scoped>
.preview-canvas {
  display: block;
  width: 96px;
  height: 128px;
  max-width: 100%;
  box-sizing: border-box;
  image-rendering: pixelated;
  image-rendering: crisp-edges;
  flex: 0 0 auto;
  border: 1px solid rgba(255, 255, 255, 0.12);
}
</style>
