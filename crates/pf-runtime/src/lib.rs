/// Script injetado automaticamente no `index.html` do jogo para habilitar:
/// - Pausa/Retomada determinística de `requestAnimationFrame` e `AudioContext`
/// - Captura instantânea de frame do `<canvas>` em PNG base64
/// - Telemetria de erros de runtime enviada ao Studio via `postMessage`
pub const BRIDGE_SCRIPT: &str = r#"<script>
(function () {
  if (window.__PF_BRIDGE__) return;

  const origRAF = window.requestAnimationFrame.bind(window);
  const origCancelRAF = window.cancelAnimationFrame.bind(window);
  const OrigAudioContext = window.AudioContext || window.webkitAudioContext;

  let paused = false;
  let queuedCallbacks = [];
  const audioContexts = [];

  if (OrigAudioContext) {
    const PatchedAudioContext = function (...args) {
      const ctx = new OrigAudioContext(...args);
      audioContexts.push(ctx);
      return ctx;
    };
    PatchedAudioContext.prototype = OrigAudioContext.prototype;
    window.AudioContext = PatchedAudioContext;
    if (window.webkitAudioContext) window.webkitAudioContext = PatchedAudioContext;
  }

  window.requestAnimationFrame = function (cb) {
    if (paused) {
      const id = Math.floor(Math.random() * 1e9);
      queuedCallbacks.push({ id, cb });
      return id;
    }
    return origRAF(cb);
  };

  window.cancelAnimationFrame = function (id) {
    queuedCallbacks = queuedCallbacks.filter((item) => item.id !== id);
    return origCancelRAF(id);
  };

  function setPaused(next) {
    if (paused === next) return;
    paused = next;
    for (const ctx of audioContexts) {
      try {
        if (paused && ctx.state === 'running') ctx.suspend();
        if (!paused && ctx.state === 'suspended') ctx.resume();
      } catch (_) {}
    }
    if (!paused) {
      const toRun = queuedCallbacks.slice();
      queuedCallbacks = [];
      for (const item of toRun) {
        origRAF(item.cb);
      }
    }
    window.parent.postMessage({ type: 'pf:paused_state', paused }, '*');
  }

  function captureFrame() {
    const canvas = document.querySelector('canvas');
    if (!canvas) {
      window.parent.postMessage({ type: 'pf:frame_captured', dataUrl: '' }, '*');
      return;
    }
    try {
      const dataUrl = canvas.toDataURL('image/png');
      window.parent.postMessage({ type: 'pf:frame_captured', dataUrl }, '*');
    } catch (err) {
      window.parent.postMessage({
        type: 'pf:runtime_error',
        message: 'Frame capture failed: ' + String(err)
      }, '*');
      window.parent.postMessage({ type: 'pf:frame_captured', dataUrl: '' }, '*');
    }
  }

  window.addEventListener('error', (ev) => {
    window.parent.postMessage({
      type: 'pf:runtime_error',
      message: (ev.message || 'Unknown error') + (ev.lineno ? ' (line ' + ev.lineno + ')' : '')
    }, '*');
  });

  window.addEventListener('unhandledrejection', (ev) => {
    window.parent.postMessage({
      type: 'pf:runtime_error',
      message: 'Unhandled rejection: ' + String(ev.reason)
    }, '*');
  });

  window.addEventListener('message', (ev) => {
    const data = ev.data;
    if (!data || typeof data !== 'object') return;
    if (data.type === 'pf:pause') setPaused(true);
    if (data.type === 'pf:resume') setPaused(false);
    if (data.type === 'pf:capture_frame') captureFrame();
  });

  window.__PF_BRIDGE__ = {
    isPaused: () => paused,
    pause: () => setPaused(true),
    resume: () => setPaused(false),
    captureFrame
  };
})();
</script>"#;

/// Injeta o script de ponte no `<head>` do HTML do jogo (ou no topo se não houver `<head>`).
pub fn inject_bridge_into_html(html: &str) -> String {
    if html.contains("window.__PF_BRIDGE__") {
        return html.to_string();
    }
    if let Some(pos) = html.to_lowercase().find("<head>") {
        let insert_at = pos + "<head>".len();
        let mut out = String::with_capacity(html.len() + BRIDGE_SCRIPT.len() + 2);
        out.push_str(&html[..insert_at]);
        out.push('\n');
        out.push_str(BRIDGE_SCRIPT);
        out.push_str(&html[insert_at..]);
        out
    } else {
        format!("{}\n{}", BRIDGE_SCRIPT, html)
    }
}

pub fn guess_mime(path: &str) -> String {
    mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_bridge_into_head_idempotently() {
        let html = "<!doctype html><html><head><title>Game</title></head><body></body></html>";
        let injected = inject_bridge_into_html(html);
        assert!(injected.contains("window.__PF_BRIDGE__"));
        assert!(injected.find("<head>").unwrap() < injected.find("window.__PF_BRIDGE__").unwrap());

        // Second call must be idempotent
        let again = inject_bridge_into_html(&injected);
        assert_eq!(injected, again);
    }

    #[test]
    fn injects_bridge_when_head_is_missing() {
        let html = "<canvas id='game'></canvas>";
        let injected = inject_bridge_into_html(html);
        assert!(injected.starts_with("<script>"));
        assert!(injected.contains("window.__PF_BRIDGE__"));
        assert!(injected.ends_with(html));
    }

    #[test]
    fn guesses_common_game_asset_mimes() {
        assert_eq!(guess_mime("index.html"), "text/html");
        assert_eq!(guess_mime("assets/sprite.png"), "image/png");
        assert_eq!(guess_mime("audio/jump.wav"), "audio/wav");
        assert_eq!(guess_mime("styles.css"), "text/css");
    }
}
