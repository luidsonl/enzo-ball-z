import { exportsReady } from "./bridge.js";

const sfxCache = new Map();
const musicCache = new Map();
let currentMusic = null;
let currentMusicId = null;
let musicVolume = 0.7;
let sfxVolume = 0.8;
let unlocked = false;

function clamp01(v) {
  const n = Number(v);
  if (!Number.isFinite(n)) return 0;
  return Math.max(0, Math.min(1, n));
}

function assetUrl(file) {
  // manifest gives paths like "assets/audio/generated/sfx/jump.wav"
  const clean = String(file || "").replace(/^\/+/, "");
  return `./${clean}`;
}

let manifest = null;
let manifestPromise = null;

async function loadManifest() {
  if (manifest) return manifest;
  if (!manifestPromise) {
    manifestPromise = fetch("./assets/audio/manifest.json", { cache: "no-cache" })
      .then((r) => (r.ok ? r.json() : null))
      .catch(() => null)
      .then((m) => { manifest = m; return m; });
  }
  return manifestPromise;
}

function ensureUnlocked() {
  if (unlocked) return;
  const unlock = () => {
    unlocked = true;
    // try resume/play silently by creating an AudioContext-less path; HTMLAudio works after gesture.
    window.removeEventListener("pointerdown", unlock);
    window.removeEventListener("keydown", unlock);
    window.removeEventListener("touchstart", unlock);
    // if music pending, apply
    if (currentMusic && currentMusic.paused) {
      currentMusic.play().catch(() => {});
    }
  };
  window.addEventListener("pointerdown", unlock, { passive: true });
  window.addEventListener("keydown", unlock);
  window.addEventListener("touchstart", unlock, { passive: true });
}

function getSfxAudio(file) {
  const url = assetUrl(file);
  if (!sfxCache.has(url)) {
    const a = new Audio(url);
    a.preload = "auto";
    sfxCache.set(url, a);
  }
  return sfxCache.get(url);
}

function playSfx(id) {
  if (!manifest || !manifest.sfx || !manifest.sfx[id]) return;
  if (sfxVolume <= 0.001) return;
  const entry = manifest.sfx[id];
  const base = getSfxAudio(entry.file);
  try {
    const a = base.cloneNode(true);
    a.volume = clamp01(sfxVolume);
    void a.play().catch(() => {});
  } catch (_) {}
}

function stopMusic() {
  if (currentMusic) {
    try { currentMusic.pause(); } catch (_) {}
    try { currentMusic.currentTime = 0; } catch (_) {}
  }
  currentMusic = null;
  currentMusicId = null;
}

function playMusic(id) {
  if (id === currentMusicId) {
    if (currentMusic) {
      currentMusic.volume = clamp01(musicVolume);
      if (currentMusic.paused && unlocked && musicVolume > 0.001) currentMusic.play().catch(() => {});
      if (musicVolume <= 0.001) { try { currentMusic.pause(); } catch (_) {} }
    }
    return;
  }
  stopMusic();
  if (!id || !manifest || !manifest.music || !manifest.music[id]) return;
  currentMusicId = id;
  const entry = manifest.music[id];
  const a = new Audio(assetUrl(entry.file));
  a.loop = !!entry.loop;
  a.preload = "auto";
  a.volume = clamp01(musicVolume);
  currentMusic = a;
  if (unlocked && musicVolume > 0.001) {
    void a.play().catch(() => {});
  }
}

function readWasmJson() {
  if (!exportsReady()) return null;
  const ex = globalThis.wasm_exports;
  if (typeof ex.enzo_audio_ptr !== "function" || typeof ex.enzo_audio_len !== "function") return null;
  const ptr = ex.enzo_audio_ptr() >>> 0;
  const len = ex.enzo_audio_len() >>> 0;
  if (!len || !ptr) return null;
  const mem = globalThis.wasm_memory;
  if (!mem || !mem.buffer) return null;
  try {
    const bytes = new Uint8Array(mem.buffer, ptr, len);
    const text = new TextDecoder().decode(bytes);
    return JSON.parse(text);
  } catch (_) {
    return null;
  }
}

export function initAudio() {
  ensureUnlocked();
  void loadManifest();
}

export function pollAudio() {
  if (!manifest) { void loadManifest(); return; }
  const data = readWasmJson();
  if (!data) return;
  if (typeof data.musicVolume === "number") musicVolume = clamp01(data.musicVolume);
  if (typeof data.sfxVolume === "number") sfxVolume = clamp01(data.sfxVolume);

  if (typeof data.music === "string") {
    playMusic(data.music);
  } else if (data.music === null) {
    // null means "no music" command
    stopMusic();
  }

  if (Array.isArray(data.events)) {
    for (const ev of data.events) {
      if (ev && ev.kind === "sfx" && typeof ev.id === "string") playSfx(ev.id);
    }
  }

  // Clear consumed SFX queue on wasm side.
  try {
    if (exportsReady() && typeof globalThis.wasm_exports.enzo_audio_clear === "function") {
      globalThis.wasm_exports.enzo_audio_clear();
    }
  } catch (_) {}
}

export function startAudioPolling(intervalMs = 80) {
  initAudio();
  setInterval(pollAudio, intervalMs);
}
