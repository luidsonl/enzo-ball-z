let fallbackActive = false;

function nativeFullscreenElement() {
  return document.fullscreenElement || document.webkitFullscreenElement || null;
}

function nativeFullscreenSupported() {
  const el = document.documentElement;
  return !!(el?.requestFullscreen || el?.webkitRequestFullscreen);
}

export function isFullscreenActive() {
  return !!nativeFullscreenElement() || fallbackActive;
}

export function syncFullscreenFallbackClass() {
  document.documentElement.classList.toggle('fullscreen-fallback', fallbackActive);
}

export async function toggleFullscreen() {
  if (isFullscreenActive()) {
    if (nativeFullscreenElement()) {
      if (document.exitFullscreen) await document.exitFullscreen();
      else if (document.webkitExitFullscreen) document.webkitExitFullscreen();
    } else {
      fallbackActive = false;
      syncFullscreenFallbackClass();
    }
    return isFullscreenActive();
  }

  const root = document.documentElement;
  if (root.requestFullscreen) {
    try {
      await root.requestFullscreen();
      fallbackActive = false;
      syncFullscreenFallbackClass();
      return isFullscreenActive();
    } catch {
      // fall through to fallback
    }
  } else if (root.webkitRequestFullscreen) {
    try {
      root.webkitRequestFullscreen();
      fallbackActive = false;
      syncFullscreenFallbackClass();
      return isFullscreenActive();
    } catch {
      // fall through to fallback
    }
  }

  // iOS/iPhone fallback when Fullscreen API is unavailable or rejected.
  fallbackActive = true;
  syncFullscreenFallbackClass();
  return true;
}

export function syncFullscreenState() {
  if (nativeFullscreenElement()) fallbackActive = false;
  syncFullscreenFallbackClass();
  return isFullscreenActive();
}
