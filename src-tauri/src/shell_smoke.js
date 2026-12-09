// Developer smoke probe, evaluated in the packaged WebView only with shell-smoke.
async (target) => {
  const report = (stage) => { document.title = `DeepHatch smoke: ${stage}`; };
  const hasLockedMarker = () =>
    document.getElementById('locked-preview')?.dataset.shell === 'locked';

  // WebKit can deliver the native Finished event before the frontend module runs.
  const ready = hasLockedMarker() || await new Promise((resolve) => {
    const observer = new MutationObserver(() => {
      if (hasLockedMarker()) finish(true);
    });
    const timer = setTimeout(() => finish(false), 5000);
    function finish(result) {
      observer.disconnect();
      clearTimeout(timer);
      resolve(result);
    }
    observer.observe(document, {
      subtree: true, childList: true, attributes: true, attributeFilter: ['data-shell'],
    });
  });
  if (!ready) return report('UI readiness timed out');
  if (document.querySelector('h1')?.textContent !== 'Vault locked'
      || document.querySelector('form, input')) {
    return report('locked UI assertions failed');
  }

  const ipc = window.__TAURI_INTERNALS__;
  if (typeof ipc?.invoke !== 'function') return report('IPC probe unavailable');
  for (const command of ['deephatch_unlock', 'plugin:window|close']) {
    let response;
    try {
      response = ipc.invoke(command);
      if (typeof response?.then !== 'function') return report('IPC probe could not run');
    } catch (_) {
      return report('IPC probe could not run');
    }
    try {
      await response;
      return report('IPC unexpectedly succeeded');
    } catch (_) { /* Expected native rejection. */ }
  }
  report('requesting navigation denial');
  window.location.assign(target);
}
