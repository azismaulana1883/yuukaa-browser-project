//! Zero-dependency JS shims injected into pages (Desktop WebView2 & Android WebView).

/// Cosmetic CSS hiding aggressive popunders, interstitial overlays, and known ad slots.
/// Safe when injected at `document_creation` (before `document.head` or `documentElement` exist)
/// and skips internal `yuukaa://` / `yuukaa.localhost` pages.
pub const COSMETIC_JS: &str = r#"(function(){
  try {
    if (location.protocol === 'yuukaa:' || (location.hostname || '').startsWith('yuukaa.')) return;
  } catch (_) {}
  function mountCosmetic() {
    if (document.getElementById('yuukaa-cosmetic')) return true;
    const root = document.head || document.documentElement;
    if (!root || typeof root.appendChild !== 'function') return false;
    const css = `
      div[style*="z-index: 2147483647"],
      div[style*="z-index: 2147483646"],
      iframe[src*="exoclick"],
      iframe[src*="popads"],
      iframe[src*="highcpm"],
      iframe[src*="doubleclick"],
      ins.adsbygoogle,
      [id*="popunder"],
      [class*="popunder"],
      [data-ad-slot],
      [data-ad-client] {
        display: none !important;
        opacity: 0 !important;
        pointer-events: none !important;
        width: 0 !important;
        height: 0 !important;
        max-height: 0 !important;
      }
    `;
    const style = document.createElement('style');
    style.id = 'yuukaa-cosmetic';
    style.textContent = css;
    root.appendChild(style);
    return true;
  }
  if (!mountCosmetic()) {
    document.addEventListener('DOMContentLoaded', () => { mountCosmetic(); }, { once: true });
    if (typeof MutationObserver === 'function') {
      const obs = new MutationObserver(() => {
        if (mountCosmetic()) obs.disconnect();
      });
      obs.observe(document, { childList: true, subtree: true });
    }
  }
})();"#;

/// Anti-tracking & lightweight anti-fingerprinting shield (no third-party calls).
pub const PRIVACY_SHIELD_JS: &str = r#"(function(){
  try {
    if (location.protocol === 'yuukaa:' || (location.hostname || '').startsWith('yuukaa.')) return;
  } catch (_) {}
  if (window.__yuukaaPrivacyInstalled) return;
  window.__yuukaaPrivacyInstalled = true;
  try {
    Object.defineProperty(navigator, 'globalPrivacyControl', { get: () => true });
    Object.defineProperty(navigator, 'doNotTrack', { get: () => '1' });
  } catch (_) {}
  try {
    const origBeacon = navigator.sendBeacon;
    if (origBeacon) {
      navigator.sendBeacon = function(url, data) {
        const u = String(url || '').toLowerCase();
        if (u.includes('/collect') || u.includes('telemetry') || u.includes('analytics') || u.includes('pixel')) {
          return true;
        }
        return origBeacon.call(this, url, data);
      };
    }
  } catch (_) {}
  try {
    const seed = Math.floor(Math.random() * 5) + 1;
    const origGet = CanvasRenderingContext2D.prototype.getImageData;
    CanvasRenderingContext2D.prototype.getImageData = function(x, y, w, h) {
      const img = origGet.call(this, x, y, w, h);
      if (img && img.data && img.data.length >= 4 && w >= 16 && h >= 16) {
        img.data[0] = (img.data[0] ^ (seed & 1));
      }
      return img;
    };
  } catch (_) {}
})();"#;

/// Universal Developer Console bridge for Desktop Console Dock & Android Console Bottom Sheet.
pub const CONSOLE_BRIDGE_JS: &str = r#"(function(){
  if (window.__yuukaaConsoleInstalled) return;
  window.__yuukaaConsoleInstalled = true;

  function safePost(payload) {
    try {
      const json = JSON.stringify(payload);
      if (window.YuukaaBridge && typeof window.YuukaaBridge.postMessage === 'function') {
        window.YuukaaBridge.postMessage(json);
      } else if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(json);
      } else if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {
        window.chrome.webview.postMessage(json);
      }
    } catch (_) {}
  }

  function fmt(args) {
    return Array.from(args).map(a => {
      if (typeof a === 'string') return a;
      if (a instanceof Error) return a.stack || a.message || String(a);
      try { return JSON.stringify(a); } catch (_) { return String(a); }
    }).join(' ');
  }

  ['log', 'info', 'warn', 'error', 'debug'].forEach(level => {
    const orig = console[level];
    console[level] = function(...args) {
      safePost({
        type: 'console',
        level,
        message: fmt(args),
        source: location.hostname || location.href
      });
      if (orig) return orig.apply(this, args);
    };
  });

  window.addEventListener('error', (ev) => {
    safePost({
      type: 'console',
      level: 'error',
      message: `${ev.message || 'Runtime error'} (${ev.filename || 'inline'}:${ev.lineno || 0})`,
      source: location.hostname || location.href
    });
  });

  window.addEventListener('unhandledrejection', (ev) => {
    const r = ev.reason;
    safePost({
      type: 'console',
      level: 'error',
      message: 'UnhandledPromiseRejection: ' + (r && (r.stack || r.message) ? (r.stack || r.message) : String(r)),
      source: location.hostname || location.href
    });
  });

  window.__yuukaaEval = function(code) {
    try {
      const res = (0, eval)(code);
      safePost({ type: 'console', level: 'log', message: '← ' + fmt([res]), source: 'repl' });
    } catch (e) {
      safePost({ type: 'console', level: 'error', message: '← ' + fmt([e]), source: 'repl' });
    }
  };
})();"#;

/// Fallback when WebView2's Chromium MouseWheelPhaseHandler latches onto a torn-down loading
/// skeleton node and drops compositor wheel deltas while still bubbling untanceled `wheel` events.
pub const SCROLL_STALL_GUARD_JS: &str = r#"(function(){
  try {
    if (location.protocol === 'yuukaa:' || (location.hostname || '').startsWith('yuukaa.')) return;
  } catch (_) {}
  if (window.__yuukaaScrollGuardInstalled) return;
  window.__yuukaaScrollGuardInstalled = true;

  let pending = null;

  function rootEl() {
    return document.scrollingElement || document.documentElement || document.body;
  }

  function getTop(el, root) {
    return el === root ? (window.scrollY || root.scrollTop || 0) : el.scrollTop;
  }

  function canScrollY(el, dy, root) {
    if (!el || el.scrollHeight <= el.clientHeight + 1) return false;
    const ov = getComputedStyle(el).overflowY;
    if (el === root) {
      if (ov === 'hidden' || ov === 'clip') return false;
    } else if (ov !== 'auto' && ov !== 'scroll' && ov !== 'overlay') {
      return false;
    }
    const top = getTop(el, root);
    return dy > 0 ? (top + el.clientHeight < el.scrollHeight - 1) : (top > 0.5);
  }

  function findScrollTarget(ev, dy) {
    const root = rootEl();
    if (!root) return null;
    const path = typeof ev.composedPath === 'function' ? ev.composedPath() : [];
    for (let i = 0; i < path.length; i++) {
      const node = path[i];
      if (!(node instanceof Element)) continue;
      if (node === document.body && node.scrollHeight <= node.clientHeight + 1) continue;
      if (canScrollY(node, dy, root)) return { el: node, root };
    }
    return canScrollY(root, dy, root) ? { el: root, root } : null;
  }

  window.addEventListener('wheel', function(ev) {
    if (!ev.isTrusted || ev.defaultPrevented || ev.ctrlKey || ev.metaKey) return;
    const mul = ev.deltaMode === 1 ? 40 : (ev.deltaMode === 2 ? window.innerHeight : 1);
    const dy = ev.deltaY * mul;
    if (!Number.isFinite(dy) || Math.abs(dy) < 2) return;

    const hit = findScrollTarget(ev, dy);
    if (!hit) return;
    const { el, root } = hit;
    const curTop = getTop(el, root);

    if (pending && pending.el === el && (pending.accDy > 0) === (dy > 0)) {
      // If Chromium already moved scrollTop natively, reset baseline and do nothing extra.
      if (Math.abs(curTop - pending.baseTop) >= 1) {
        pending.baseTop = curTop;
        pending.accDy = dy;
      } else {
        pending.accDy = Math.max(-900, Math.min(900, pending.accDy + dy));
      }
      return;
    }

    if (pending) clearTimeout(pending.timer);
    const state = { el, root, baseTop: curTop, accDy: dy, timer: 0 };
    pending = state;
    state.timer = setTimeout(function() {
      if (pending !== state) return;
      pending = null;
      const nowTop = getTop(state.el, state.root);
      if (Math.abs(nowTop - state.baseTop) < 1 && Math.abs(state.accDy) >= 2) {
        if (state.el === state.root) {
          window.scrollBy({ left: 0, top: state.accDy, behavior: 'instant' });
        } else {
          state.el.scrollBy({ left: 0, top: state.accDy, behavior: 'instant' });
        }
      }
    }, 96);
  }, { passive: true });
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_guard_skips_internal_pages_and_respects_prevent_default() {
        assert!(SCROLL_STALL_GUARD_JS.contains("yuukaa:"));
        assert!(SCROLL_STALL_GUARD_JS.contains("defaultPrevented"));
        assert!(SCROLL_STALL_GUARD_JS.contains("passive: true"));
    }
}
