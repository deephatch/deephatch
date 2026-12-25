// Dedicated synthetic benchmark. Keep raw IPC separate from renderer work.
(async () => {
  let stage = "listeners";
  try {
    const byId = id => document.getElementById(id);
    const { invoke } = window.__TAURI__.core;
    let locks = 0;
    let readySince;
    const resetReady = () => { readySince = undefined; };
    window.addEventListener("blur", resetReady);
    document.addEventListener("visibilitychange", resetReady);
    await window.__TAURI__.event.listen("demo-locked", () => { locks++; resetReady(); });
    // WebKit may report focus before startup focus/lock events settle. Require
    // continuous foreground frames and a ready locked renderer in one budget.
    const deadline = performance.now() + 5000;
    let lastFrame;
    const observe = () => {
      const now = performance.now();
      if (document.hidden || !document.hasFocus() || byId("unlock")?.disabled !== false ||
          !byId("workspace")?.hidden || now - lastFrame > 100) resetReady();
      else readySince ??= now;
      lastFrame = now;
      frameId = requestAnimationFrame(observe);
    };
    let frameId = requestAnimationFrame(observe);
    try {
      while (readySince === undefined || lastFrame - readySince < 300 || performance.now() - lastFrame > 100) {
        stage = byId("unlock")?.disabled !== false ? "unlock disabled" :
          !document.hasFocus() || document.hidden ? "document focus" : "startup frames";
        if (performance.now() >= deadline) throw new Error();
        await new Promise(resolve => setTimeout(resolve, 25));
      }
    } finally {
      cancelAnimationFrame(frameId);
      window.removeEventListener("blur", resetReady);
      document.removeEventListener("visibilitychange", resetReady);
    }
    const baseline = locks;
    stage = "ipc";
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
    stage = "ipc lock";
    await invoke("demo_lock", { session });
    // Lock events can arrive after the command resolves. Wait for delivery
    // before opening the second session through the application's actual UI.
    const search = byId("search");
    const list = byId("items");
    const status = byId("results-status");
    const check = condition => { if (!condition) throw new Error(); };
    const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
    const waitFor = async ready => {
      const end = performance.now() + 4000;
      while (!ready()) {
        check(performance.now() < end && !document.hidden && document.hasFocus());
        await frame();
      }
    };
    // The result budget includes dispatch and the first frame. A WebView
    // can suspend frame delivery when hidden, so also arm a wall-time timer.
    const waitForResults = (start, count) => new Promise((resolve, reject) => {
      const end = start + 4000;
      let frameId;
      const fail = reason => {
        stage = reason;
        cancelAnimationFrame(frameId);
        clearTimeout(timer);
        reject(new Error());
      };
      const inspect = () => {
        if (document.hidden) return fail("results hidden");
        if (locks !== baseline + 1 || byId("workspace").hidden) return fail("results locked");
        if (!document.hasFocus() || document.activeElement !== search) return fail("results focus");
        if (performance.now() >= end) return fail("results deadline");
        if (!byId("retry").hidden) return fail("results rejected");
        const text = byId("item-count").textContent;
        if (text === "") {
          frameId = requestAnimationFrame(inspect);
          return;
        }
        if (text !== String(count)) return fail("results count");
        clearTimeout(timer);
        resolve();
      };
      const timer = setTimeout(() => fail(document.hidden ? "results hidden" : "results deadline"),
        Math.max(0, end - performance.now()));
      frameId = requestAnimationFrame(inspect);
    });
    const key = key => document.activeElement.dispatchEvent(new KeyboardEvent("keydown", {
      key, bubbles: true, cancelable: true,
    }));
    await waitFor(() => locks === baseline + 1 && !byId("unlock").disabled);
    stage = "renderer unlock";
    byId("unlock").click();
    await waitFor(() => document.activeElement === search && list.childElementCount === 32);

    for (const [query, count, first] of [
      ["title 0998", 10, "note-09980"], ["09999", 1, "note-09999"], ["absent", 0, undefined],
    ]) {
      const samples = [];
      for (let i = 0; i < 220; i++) {
        stage = "input";
        check(document.activeElement === search);
        search.value = query;
        const input = new InputEvent("input", { bubbles: true });
        const start = performance.now();
        search.dispatchEvent(input);
        // Every dispatch clears the last page, even for repeated input.
        check(!list.childElementCount && !byId("item-count").textContent);
        await waitForResults(start, count);
        stage = "layout";
        const row = list.querySelector("button[data-item]");
        // Force layout of the first result or the visible empty-state message.
        // An animation frame cannot prove presentation by the OS compositor.
        const rect = (row ?? status).getBoundingClientRect();
        const elapsed = performance.now() - start;
        stage = "results deadline";
        check(elapsed >= 0 && elapsed < 4000);
        stage = "layout";
        check(list.childElementCount === count && row?.dataset.item === first);
        check(rect.height > 1 && rect.width > 1 && rect.top >= 0 && rect.top < innerHeight);
        if (row) check(rect.top < list.getBoundingClientRect().bottom && row.tabIndex === 0);
        else check(status.textContent === "No items match this search.");
        // These events stay inside this document. Check keyboard focus outside
        // the measurement, without invoking a global shortcut or selecting data.
        stage = "keyboard";
        key("ArrowDown");
        if (row) {
          check(document.activeElement === row);
          key("ArrowUp");
        }
        check(document.activeElement === search);
        if (i >= 20) samples.push(elapsed);
      }
      samples.sort((a, b) => a - b);
      timings.push(Math.round(samples[189] * 1000));
    }
    stage = "renderer lock";
    key("Escape");
    await waitFor(() => locks === baseline + 2 && !byId("unlock").disabled && byId("workspace").hidden);
    check(!search.value && !list.childElementCount && !status.textContent && !byId("item-id").textContent);
    document.title = "DeepHatch search smoke: " + JSON.stringify(timings);
  } catch {
    document.title = "DeepHatch search smoke: failed " + stage;
  }
})();
