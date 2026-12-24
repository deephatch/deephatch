// Dedicated synthetic benchmark. Measure native invocation through deserialized
// summaries in this WebView, excluding setup, DOM updates and assertion cost.
(async () => {
  try {
    const deadline = performance.now() + 5000;
    while (!document.hasFocus() || document.getElementById("unlock")?.disabled !== false) {
      if (performance.now() >= deadline) throw new Error();
      await new Promise(resolve => setTimeout(resolve, 25));
    }
    const { invoke } = window.__TAURI__.core;
    const { session } = await invoke("demo_unlock");
    const timings = [];
    for (const [query, count, first] of [
      ["synthetic", 100, "note-00000"], ["09999", 1, "note-09999"], ["absent", 0, undefined],
    ]) {
      const samples = [];
      for (let i = 0; i < 220; i++) {
        const start = performance.now();
        const rows = await invoke("demo_search", { session, query });
        const elapsed = performance.now() - start;
        if (rows.length !== count || rows[0]?.id !== first) throw new Error();
        if (i >= 20) samples.push(elapsed);
      }
      samples.sort((a, b) => a - b);
      timings.push(Math.round(samples[189] * 1000));
    }
    await invoke("demo_lock", { session });
    document.title = "DeepHatch search smoke: " + JSON.stringify(timings);
  } catch {
    document.title = "DeepHatch search smoke: failed";
  }
})();
