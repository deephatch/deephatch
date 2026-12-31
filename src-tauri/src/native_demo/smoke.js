// Fixed scenario evaluated only by the opt-in native-demo-smoke feature.
(async () => {
  const live = window.__DEEPHATCH_LOCAL__ === true;
  const initialCount = live ? 5 : 6;
  // This is a request marker, never the fixture password. Only the separate
  // smoke executable can use it to read the test password natively.
  const marker = "local-smoke-request";
  let unexpectedLock;
  let archiveReadback = false;
  let archiveCleared = false;
  let archiveLogin = false;
  const report = (value) => {
    document.title = `DeepHatch native demo smoke: ${unexpectedLock ?? value}`;
  };
  const byId = (id) => document.getElementById(id);
  const rows = () => [...byId("items").querySelectorAll("button[data-item]")];
  const assert = (test) => { if (!test) throw new Error("smoke assertion"); };
  const waitFor = async (test) => {
    const deadline = Date.now() + (live ? 16000 : 4200);
    while (!test()) {
      if (Date.now() >= deadline) throw new Error("smoke wait");
      await new Promise((resolve) => setTimeout(resolve, 25));
    }
  };
  const within = async (promise) => {
    let timer;
    try {
      return await Promise.race([promise, new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error("smoke wait")), 4200);
      })]);
    } finally {
      clearTimeout(timer);
    }
  };
  const key = (target, value) => target.dispatchEvent(new KeyboardEvent("keydown", {
    key: value, bubbles: true, cancelable: true,
  }));
  const locked = () => !byId("gate").hidden && byId("workspace").hidden &&
    byId("lock").hidden && rows().length === 0 && byId("search").value === "" &&
    byId("item-id").textContent === "" && byId("detail-title").textContent === "" &&
    byId("note-body").hidden && byId("note-body").textContent === "" && !byId("note-status").textContent &&
    byId("revealed-content").hidden && !byId("item-fields").childElementCount &&
    byId("otp-card").hidden && !byId("otp-code").textContent && !byId("otp-countdown").textContent &&
    byId("receipt-banner").hidden && !byId("receipt-summary").textContent && !byId("receipt-rows").childElementCount &&
    !byId("receipt-dialog").open &&
    (live ? byId("password").value === "" : byId("type-filter")?.value === "");
  let stage = "required DOM";
  let lockEvents = 0;
  let expectedLocks;
  const focused = () => !document.hidden && document.hasFocus();
  // Capture transient events even when the document has focus again by the
  // time a wait expires. Never include DOM values or arbitrary event payloads.
  let signal;
  let resetStartup;
  const observe = (kind) => {
    resetStartup?.();
    if (expectedLocks !== undefined && !signal) signal = kind;
  };
  window.addEventListener("blur", () => observe("blur"));
  window.addEventListener("pagehide", () => observe("pagehide"));
  document.addEventListener("visibilitychange", () => { if (document.hidden) observe("hidden"); });
  document.addEventListener("cancel", () => observe("cancel"), true);
  const onLock = (event) => {
    lockEvents++;
    resetStartup?.();
    if (expectedLocks === undefined || unexpectedLock) return;
    const kind = event.payload === "timeout" ? "timeout" :
      event.payload === "inactive" ? "inactive" :
      byId("gate-status")?.textContent === "The vault locked after the window paused." ? "pause" :
      signal ?? (focused() ? "none" : "unfocused");
    unexpectedLock = `failed unexpected lock|${stage}|${kind}`;
    report(unexpectedLock);
  };
  const open = async () => {
    assert(focused() && locked() && !byId("unlock").disabled);
    signal = undefined;
    expectedLocks = lockEvents;
    if (live) {
      const password = byId("password");
      assert(password.type === "password" && !password.value);
      password.value = marker;
      key(password, "Enter");
      assert(!password.value);
    } else {
      byId("unlock").click();
    }
    await waitFor(() => {
      if (byId("workspace").hidden) return false;
      stage = "unlock results";
      if (rows().length !== initialCount) return false;
      stage = "unlock focus";
      return focused() && document.activeElement === byId("search");
    });
  };
  try {
    const controls = [
      "gate", "workspace", "lock", "unlock", "items", "search", "item-id",
      "detail-title", "note-body", "reveal", "revealed-content", "item-fields",
      "otp-card", "otp-code", "otp-toggle", "otp-countdown",
    ];
    await waitFor(() => controls.every((id) => byId(id)));

    stage = "IPC listeners";
    const ipc = window.__TAURI__;
    assert(typeof ipc?.core?.invoke === "function" && typeof ipc?.event?.listen === "function");
    const { core } = ipc;
    let focusLost = false;
    await within(Promise.all([
      ipc.event.listen("demo-locked", onLock),
      ipc.event.listen("demo-smoke-focus-lost", () => { focusLost = true; }),
    ]));

    stage = "unlock disabled";
    await waitFor(() => !byId("unlock").disabled);
    stage = "initial lock";
    assert(locked());

    stage = "document focus";
    // WebKit can briefly report focus before native startup events arrive.
    // Require continuous readiness for the first unlock within one wait budget.
    let frame, firstPaint, lastPaint, paints;
    resetStartup = () => { firstPaint = lastPaint = undefined; paints = 0; };
    resetStartup();
    const ready = () => focused() && !byId("unlock").disabled && locked();
    const paint = () => {
      const now = performance.now();
      if (!ready()) {
        resetStartup();
      } else {
        if (lastPaint !== undefined && now - lastPaint > 100) resetStartup();
        firstPaint ??= now;
        lastPaint = now;
        paints++;
      }
      frame = requestAnimationFrame(paint);
    };
    frame = requestAnimationFrame(paint);
    try {
      await waitFor(() => {
        if (!ready()) resetStartup();
        return paints >= 4 && lastPaint - firstPaint >= 300 && performance.now() - lastPaint <= 100;
      });
    } finally {
      cancelAnimationFrame(frame);
      resetStartup = undefined;
    }
    stage = "unlock";
    await open();
    assert(document.activeElement === byId("search"));

    stage = "reveal";
    const fields = byId("item-fields");
    const reveal = byId("reveal");
    const logins = rows().filter(row => row.dataset.item === "synthetic-login");
    assert(logins.length === (live ? 0 : 1));
    if (!live) {
      logins[0].click();
      await waitFor(() => byId("item-id").textContent === "synthetic-login");
      assert(byId("edit-item").hidden && !byId("login-mask").hidden && !fields.childElementCount &&
        reveal.textContent === "Reveal login and password");
      reveal.click();
      await waitFor(() => fields.querySelectorAll("dd").length === 3);
      assert(byId("login-mask").hidden && !fields.querySelector("a, input") &&
        fields.lastElementChild.textContent && reveal.textContent === "Hide login and password");
      reveal.click();
      assert(!fields.childElementCount && !byId("login-mask").hidden);
      stage = "otp";
      const enabled = window.__DEEPHATCH_OTP__ === true;
      assert(byId("otp-card").hidden === !enabled && !byId("otp-code").textContent);
      if (enabled) {
        // Avoid crossing a time window during the quick reveal/hide check.
        if (Date.now() % 30000 > 29000) await waitFor(() => Date.now() % 30000 < 2000);
        const toggle = byId("otp-toggle");
        toggle.focus();
        toggle.click();
        await waitFor(() => /^[0-9]{6}$/.test(byId("otp-code").textContent));
        assert(document.activeElement === toggle && byId("otp-countdown").textContent &&
          !fields.childElementCount && !byId("login-mask").hidden);
        toggle.click();
        assert(!byId("otp-code").textContent && !byId("otp-countdown").textContent);
      }
      stage = "reveal";
    }
    for (const kind of ["card", "identity"]) {
      const row = rows().find(item => item.querySelector(".item-title").textContent === "Sample " + kind);
      row.click();
      await waitFor(() => byId("item-id").textContent === row.dataset.item);
      assert(byId("edit-item").hidden);
      assert(byId("otp-card").hidden && !fields.childElementCount && reveal.textContent === "Reveal " + kind + " details");
      reveal.click();
      await waitFor(() => reveal.getAttribute("aria-expanded") === "true");
      assert(byId("note-body").hidden && !byId("note-body").textContent);
      if (live) {
        assert(!fields.childElementCount &&
          byId("note-status").textContent ===
            "No supported " + kind + " fields were returned. Open DeepHatch Native Demo for filled examples.");
      } else {
        const values = [...fields.querySelectorAll("dd")].map(value => value.textContent);
        assert(!fields.hidden && values.includes(kind === "card" ? "0000000000000000" : "alex@example.invalid"));
      }
      reveal.click();
      assert(!fields.childElementCount && reveal.getAttribute("aria-expanded") === "false" &&
        byId("note-status").textContent === "Details are hidden.");
    }

    stage = "search";
    const search = byId("search");
    search.focus();
    search.value = "Shared";
    search.dispatchEvent(new InputEvent("input", { bubbles: true, data: "Shared" }));
    await waitFor(() => rows().length === 2);
    const [first, second] = rows().map((row) => row.dataset.item);
    assert(first && second && first !== second);
    if (!live) assert(first === "synthetic-note-north" && second === "synthetic-note-south");
    assert(rows().every((row) => row.querySelector(".item-title").textContent === "Shared title"));
    key(search, "ArrowDown");
    assert(document.activeElement.dataset.item === first);
    document.activeElement.click();
    await waitFor(() => byId("item-id").textContent === first);
    const firstButton = document.activeElement;
    byId("reveal").click();
    await waitFor(() => !byId("note-body").hidden);
    const firstNote = byId("note-body").textContent;
    firstButton.focus();
    key(firstButton, "End");
    assert(document.activeElement.dataset.item === second);
    document.activeElement.click();
    await waitFor(() => byId("item-id").textContent === second);
    assert(byId("note-body").hidden && byId("note-body").textContent === "");

    stage = "reveal";
    byId("reveal").click();
    await waitFor(() => !byId("note-body").hidden);
    const secondNote = byId("note-body").textContent;
    const expected = ["Synthetic detail for the north note.", "Synthetic detail for the south note."];
    assert(firstNote !== secondNote && expected.includes(firstNote) && expected.includes(secondNote));
    if (!live) assert(firstNote === expected[0]);

    if (live) {
      stage = "lock";
      expectedLocks = undefined;
      await waitFor(() => locked() && byId("gate-status").textContent === "Vault locked after inactivity.");
      stage = "idle reopen";
      await open();
      stage = "search";
      search.value = "Shared";
      search.dispatchEvent(new InputEvent("input", { bubbles: true, data: "Shared" }));
      await waitFor(() => rows().length === 2);
      rows()[0].click();
      await waitFor(() => !byId("note-card").hidden);
      byId("reveal").click();
      await waitFor(() => !byId("note-body").hidden);
    }

    stage = "filter";
    const filter = byId("type-filter");
    if (live) assert(!filter);
    else {
      assert(filter.options.length === 23 && filter.value === "" && filter.options[0].textContent === "All types");
      filter.focus();
      filter.value = "card";
      filter.dispatchEvent(new Event("change", { bubbles: true }));
      assert(search.value === "Shared" && !byId("item-id").textContent && !byId("note-body").textContent);
      await waitFor(() => byId("results-status").textContent === "No matches. Change the type or search.");
      assert(document.activeElement === filter && !rows().length && byId("item-count").textContent === "0");
      search.value = "";
      search.dispatchEvent(new InputEvent("input", { bubbles: true }));
      await waitFor(() => rows().length === 1 && rows()[0].dataset.item === "synthetic-card");
      assert(filter.value === "card" && byId("item-count").textContent === "1");
    }
    if (window.__DEEPHATCH_QUICK__) {
      byId("quick-access").click();
      await waitFor(() => document.activeElement === search && rows().length === initialCount);
      assert((live || !filter.value) && !search.value && byId("note-body").hidden && !byId("note-body").textContent);
    }

    const addedRecords = [];
    const draftEmpty = () => [...byId("composer").querySelectorAll("input, textarea")].every(input => !input.value);
    const chooseType = (kind) => {
      const select = byId("draft-kind");
      select.value = kind;
      select.dispatchEvent(new Event("change", { bubbles: true }));
    };
    const importing = window.__DEEPHATCH_IMPORT__ === true && !live;
    assert(byId("sample-import").hidden === !importing);
    if (live) {
      assert(byId("new-note").hidden && !byId("draft-password") && !byId("generator") &&
        !byId("structured-draft") && !byId("draft-kind").querySelector("optgroup"));
    } else {
      stage = "create";
      byId("new-note").click();
      assert(byId("composer").open && document.activeElement === byId("draft-title"));
      byId("save-note").click();
      assert(byId("compose-error").textContent && byId("composer").open);
      byId("draft-title").value = "Synthetic session item";
      byId("draft-note").value = "Synthetic ephemeral body";
      byId("save-note").click();
      await waitFor(() => !byId("composer").open && rows().length === initialCount + 1 &&
        byId("detail-title").textContent === "Synthetic session item");
      const created = byId("item-id").textContent;
      assert(!filter.value && created.startsWith("session-note-") && document.activeElement.dataset.item === created);
      assert(!byId("draft-title").value && !byId("draft-note").value && byId("note-body").hidden);
      search.value = "session item";
      search.dispatchEvent(new InputEvent("input", { bubbles: true }));
      await waitFor(() => rows().length === 1 && rows()[0].dataset.item === created);
      rows()[0].click();
      await waitFor(() => !byId("note-card").hidden);
      byId("reveal").click();
      await waitFor(() => byId("note-body").textContent === "Synthetic ephemeral body");
      const edit = async () => {
        stage = "edit begin";
        assert(!byId("edit-item").hidden);
        const title = byId("detail-title").textContent;
        byId("edit-item").click();
        // Opening the dialog precedes the native revision and editable draft.
        await waitFor(() => {
          if (!byId("composer").open || byId("remove-item").hidden) return false;
          stage = "edit draft";
          return !byId("save-note").disabled && byId("draft-title").value === title &&
            focused() && document.activeElement === byId("draft-title");
        });
        assert(byId("draft-kind").disabled && document.activeElement === byId("draft-title"));
        assert(!fields.childElementCount && byId("note-body").hidden && !byId("note-body").textContent);
      };
      const update = async (id, value) => {
        stage = "edit save";
        byId("draft-title").value = value;
        byId("save-note").click();
        // A save closes the dialog, refreshes the list and selects the updated ID.
        await waitFor(() => {
          if (byId("composer").open) return false;
          stage = "edit refresh";
          if (byId("detail-title").textContent !== value || byId("item-id").textContent !== id) return false;
          stage = "edit focus";
          return focused() && document.activeElement?.dataset.item === id;
        });
        assert(draftEmpty() && byId("item-id").textContent === id && document.activeElement.dataset.item === id);
        assert(!fields.childElementCount && byId("note-body").hidden && !search.value);
        stage = "edit reveal";
      };
      await edit();
      assert(byId("draft-note").value === "Synthetic ephemeral body");
      byId("draft-note").value = "Updated example";
      await update(created, "Updated session item");
      reveal.click();
      await waitFor(() => byId("note-body").textContent === "Updated example");
      await edit();
      stage = "edit cancel";
      byId("cancel-note").click();
      await waitFor(() => !byId("composer").open && document.activeElement === byId("edit-item"));
      assert(draftEmpty() && byId("note-body").hidden);
      for (const [kind, draft, expected] of [
        ["card", { holder: "Example Tester", digits: "0123", month: "08", year: "2030" },
          ["Example Tester", "0000000000000123", "08", "2030"]],
        ["identity", { first: "Example", last: "Tester", alias: "practice" },
          ["Example", "Tester", "practice@example.invalid"]],
      ]) {
        stage = "create";
        byId("new-note").click();
        assert(byId("composer").open && draftEmpty());
        chooseType(kind);
        const title = "Synthetic session item " + kind;
        byId("draft-title").value = title;
        for (const [key, value] of Object.entries(draft)) {
          const input = byId("draft-" + key);
          assert(!input.disabled && input.getClientRects().length > 0);
          input.value = value;
        }
        byId("save-note").click();
        await waitFor(() => !byId("composer").open && rows().length === initialCount + 2 + addedRecords.length &&
          byId("detail-title").textContent === title);
        const id = byId("item-id").textContent;
        assert(id.startsWith("session-record-") && document.activeElement.dataset.item === id);
        addedRecords.push(id);
        assert(draftEmpty() && !fields.childElementCount && reveal.textContent === "Reveal " + kind + " details");
        reveal.click();
        await waitFor(() => reveal.getAttribute("aria-expanded") === "true");
        const values = [...fields.querySelectorAll("dd")].map(node => node.textContent);
        assert(!fields.hidden && values.length === expected.length && expected.every(value => values.includes(value)));
        assert(byId("note-body").hidden && !byId("note-body").textContent);
        await edit();
        assert(byId("copy-note").hidden);
        for (const [key, value] of Object.entries(draft)) assert(byId("draft-" + key).value === value);
        const card = kind === "card";
        byId(card ? "draft-digits" : "draft-alias").value = card ? "3210" : "revised";
        await update(id, "Updated session item " + kind);
        reveal.click();
        await waitFor(() => fields.textContent.includes(card ? "0000000000003210" : "revised@example.invalid"));
      }
      await edit();
      stage = "delete";
      byId("remove-item").click();
      assert(document.activeElement === byId("keep-item") && byId("note-form").hidden);
      byId("keep-item").click();
      assert(byId("draft-alias").value === "revised");
      byId("remove-item").click();
      byId("confirm-remove").click();
      await waitFor(() => !byId("composer").open && rows().length === initialCount + 2 && document.activeElement === search);
      assert(draftEmpty() && rows().every(row => row.dataset.item !== addedRecords[1]));

      stage = "create";
      byId("new-note").click();
      chooseType("sample_login");
      const secret = byId("draft-password");
      assert(secret.type === "password" && !secret.form && secret.autocomplete === "off");
      byId("draft-title").value = "Session practice";
      byId("draft-website").value = "practice-site";
      byId("draft-username").value = "practice.user";
      secret.value = " example only ";
      const openGenerator = byId("open-generator");
      const generate = byId("generate");
      const use = byId("use-generated");
      openGenerator.click();
      assert(use.disabled && byId("generation-length").value === "24" &&
        byId("generation-digits").checked && byId("generation-symbols").checked);
      generate.click();
      await waitFor(() => !use.disabled);
      assert(secret.value === " example only " && generate.textContent === "Regenerate");
      generate.click();
      await waitFor(() => !use.disabled);
      byId("discard-generated").click();
      assert(byId("generator").hidden && secret.value === " example only " && use.disabled);
      byId("save-note").click();
      await waitFor(() => !byId("composer").open && byId("detail-title").textContent === "Session practice");
      const loginId = byId("item-id").textContent;
      addedRecords.push(loginId);
      assert(loginId.startsWith("session-record-") && draftEmpty() && !fields.childElementCount &&
        !byId("login-mask").hidden && byId("otp-card").hidden && reveal.textContent === "Reveal login and password");
      reveal.click();
      await waitFor(() => fields.childElementCount === 6);
      assert(!fields.querySelector("a, input") && fields.textContent.includes("https://practice-site.example.invalid") &&
        fields.textContent.includes("practice.user") && fields.lastElementChild.textContent === " example only ");
      await edit();
      assert(secret.value === " example only " && secret.type === "password");
      stage = "edit generator";
      openGenerator.click();
      generate.click();
      await waitFor(() => !use.disabled);
      const mode = byId("generation-mode");
      mode.value = "passphrase";
      mode.dispatchEvent(new Event("change", { bubbles: true }));
      assert(use.disabled && byId("generation-words").value === "10");
      generate.click();
      await waitFor(() => !use.disabled);
      assert(secret.value === " example only ");
      use.click();
      assert(secret.type === "password" && secret.value.split("-").length === 10 &&
        byId("generator").hidden && use.disabled && !byId("generation-status").textContent);
      await update(loginId, "Updated practice");
      assert(!byId("login-mask").hidden && byId("otp-card").hidden);
      reveal.click();
      await waitFor(() => fields.lastElementChild?.textContent.split("-").length === 10);
      await edit();
      stage = "delete";
      byId("remove-item").click();
      byId("confirm-remove").click();
      await waitFor(() => !byId("composer").open && rows().length === initialCount + 2 && document.activeElement === search);
      assert(draftEmpty() && rows().every(row => row.dataset.item !== loginId));

      stage = "create";
      byId("new-note").click();
      chooseType("sample_password");
      assert(!secret.disabled && secret.type === "password" && byId("draft-website").disabled &&
        byId("draft-username").disabled && !byId("draft-username").getClientRects().length);
      byId("draft-title").value = "Spare example";
      secret.value = " separate example ";
      byId("save-note").click();
      await waitFor(() => !byId("composer").open && byId("detail-title").textContent === "Spare example");
      const passwordId = byId("item-id").textContent;
      addedRecords.push(passwordId);
      assert(passwordId.startsWith("session-record-") && document.activeElement.dataset.item === passwordId &&
        draftEmpty() && !fields.childElementCount && !byId("login-mask").hidden && byId("otp-card").hidden &&
        reveal.textContent === "Reveal password");
      reveal.click();
      await waitFor(() => fields.childElementCount === 2);
      assert(fields.firstElementChild.textContent === "Password" && fields.lastElementChild.textContent === " separate example ");
      reveal.click();
      assert(!fields.childElementCount && !byId("login-mask").hidden);
      await edit();
      stage = "edit generator";
      assert(byId("copy-note").hidden && secret.type === "password" && secret.value === " separate example ");
      openGenerator.click();
      generate.click();
      await waitFor(() => !use.disabled);
      assert(secret.value === " separate example ");
      use.click();
      assert(secret.value.length === 24 && secret.type === "password" && byId("generator").hidden);
      await update(passwordId, "Updated spare");
      assert(!byId("login-mask").hidden && !fields.childElementCount);
      reveal.click();
      await waitFor(() => fields.childElementCount === 2 && fields.lastElementChild.textContent.length === 24);
      await edit();
      stage = "delete";
      byId("remove-item").click();
      byId("confirm-remove").click();
      await waitFor(() => !byId("composer").open && rows().length === initialCount + 2 && document.activeElement === search);
      assert(draftEmpty() && rows().every(row => row.dataset.item !== passwordId));

      for (const [kind, values] of [
        ["sample_api_credential", ["Sample service", "Read only", " fictional token "]],
        ["sample_ssh_key", ["Sample project", "demo.example.invalid"]],
      ]) {
        stage = "structured";
        byId("new-note").click();
        chooseType(kind);
        const inputs = () => [...byId("structured-draft").querySelectorAll("input")];
        const draft = inputs();
        assert(draft.length === values.length && draft.every(input => input.autocomplete === "off") &&
          !openGenerator.getClientRects().length);
        if (kind === "sample_ssh_key") assert(byId("structured-hint").textContent.includes("Metadata only"));
        else assert(draft[2].type === "password");
        byId("draft-title").value = "Structured example";
        draft.forEach((input, index) => { input.value = values[index]; });
        byId("save-note").click();
        await waitFor(() => !byId("composer").open && byId("detail-title").textContent === "Structured example" &&
          document.activeElement?.dataset.item === byId("item-id").textContent);
        const id = byId("item-id").textContent;
        addedRecords.push(id);
        assert(id.startsWith("session-record-") && draft.every(input => !input.value && !input.isConnected) &&
          !fields.childElementCount && !byId("login-mask").hidden && byId("otp-card").hidden);
        reveal.click();
        await waitFor(() => fields.childElementCount === values.length * 2);
        assert([...fields.querySelectorAll("dd")].every((node, index) => node.textContent === values[index]));
        await edit();
        stage = "structured";
        assert(inputs().length === values.length && inputs().every((input, index) => input.value === values[index]));
        inputs()[0].value = "Revised sample";
        await update(id, "Revised example");
        stage = "structured";
        assert(!byId("login-mask").hidden && !inputs().length);
        reveal.click();
        await waitFor(() => fields.querySelector("dd")?.textContent === "Revised sample");
        await edit();
        stage = "structured";
        byId("remove-item").click();
        byId("confirm-remove").click();
        await waitFor(() => !byId("composer").open && rows().length === initialCount + 2 && document.activeElement === search);
        assert(draftEmpty() && !inputs().length && rows().every(row => row.dataset.item !== id));
      }

      rows().find(row => row.dataset.item === created).click();
      await waitFor(() => byId("item-id").textContent === created);
      await edit();
      stage = "copy";
      const copy = byId("copy-note");
      assert(!copy.hidden);
      byId("draft-title").value = "  UPDATED SESSION ITEM  ";
      copy.click();
      assert(byId("compose-error").textContent && document.activeElement === byId("draft-title"));
      byId("draft-title").value = "Copied session item";
      byId("draft-note").value = "Separate synthetic copy";
      copy.click();
      await waitFor(() => !byId("composer").open && rows().length === initialCount + 3 &&
        byId("detail-title").textContent === "Copied session item");
      const copied = byId("item-id").textContent;
      assert(copied !== created && copied.startsWith("session-note-") && document.activeElement.dataset.item === copied);
      assert(draftEmpty() && byId("note-body").hidden && !byId("note-body").textContent);
      reveal.click();
      await waitFor(() => byId("note-body").textContent === "Separate synthetic copy");
      rows().find(row => row.dataset.item === created).click();
      await waitFor(() => byId("item-id").textContent === created);
      assert(byId("note-body").hidden && byId("detail-title").textContent === "Updated session item");
      reveal.click();
      await waitFor(() => byId("note-body").textContent === "Updated example");
      if (importing) {
        stage = "import";
        byId("new-note").click();
        byId("draft-title").value = "1PASSWORD SAMPLE CARD";
        byId("draft-note").value = "Original fictional note";
        byId("save-note").click();
        await waitFor(() => !byId("composer").open && byId("detail-title").textContent === "1PASSWORD SAMPLE CARD");
        const original = byId("item-id").textContent;
        const source = byId("import-source");
        const confirm = byId("import-confirm");
        const openPreview = async (key) => {
          byId("sample-import").click();
          if (key !== source.value) {
            source.value = key;
            source.dispatchEvent(new Event("change"));
          }
          await waitFor(() => byId("import-rows").childElementCount === (key === "archive" ? 5 : 7));
          assert(byId("note-body").hidden && !byId("note-body").textContent && !fields.childElementCount);
        };
        for (const [key, name] of [["one_password", "1Password"], ["bitwarden", "Bitwarden"]]) {
          await openPreview(key);
          assert(confirm.disabled && byId("import-status").textContent.includes("3 omitted"));
          const choices = () => [...byId("import-rows").querySelectorAll("input[name=sample-item]")];
          const one = key === "one_password";
          const note = one ? "1" : "2";
          const blocked = byId("login-warning-" + (one ? "2" : "1"));
          assert(blocked && !blocked.closest("li").querySelector("input, a, button") &&
            blocked.textContent.includes(one ? "Counter-based codes (HOTP)" : "Time-based codes (TOTP)") &&
            blocked.textContent.includes("and passkeys won’t transfer") &&
            blocked.textContent.includes(one ? "advance the counter" : "set up and verify") &&
            blocked.textContent.includes("new passkey and test sign-in"));
          assert(!byId("import-rows").textContent.includes(one ? "TOTP" : "HOTP") &&
            byId("login-warning-7").textContent.includes("If you use either"));
          assert(choices().map(input => input.value).join() === [note, "5", "6", "7"].join());
          byId("open-guide").click();
          const picker = byId("guide-category");
          await waitFor(() => picker.options.length === 24 && document.activeElement === picker);
          const checks = byId("guide-checks");
          assert(confirm.disabled && checks.querySelectorAll("h4").length === 6);
          assert(checks.textContent.includes("Credential Exchange") && checks.textContent.includes("authenticator"));
          const example = byId("example-fields");
          const toggle = byId("example-toggle");
          for (let index = 0; index < 23; index++) {
            picker.selectedIndex = index;
            picker.dispatchEvent(new Event("change"));
            assert(!byId("guide-example").hidden && example.childElementCount >= 6 &&
              [...example.querySelectorAll("dd")].every(node => node.textContent === "Hidden"));
            toggle.click();
            assert(toggle.textContent === "Hide example" && !example.querySelector("a, input") &&
              [...example.querySelectorAll("dd")].every(node => node.textContent !== "Hidden"));
            if (picker.value === "Password") {
              const guide = byId("guide-detail").textContent;
              assert(guide.includes("Masked offline sample with explicit reveal") && guide.includes("Session only") &&
                guide.includes("Keep the source · no transfer") && example.textContent.includes("Not included"));
            }
            if (picker.value === "Login") assert(example.textContent.includes("gallery.example.invalid"));
            if (picker.value === "SSH Key") {
              assert(example.textContent.includes("Demo repository access"));
              assert(byId("guide-detail").textContent.includes("Session only · metadata only"));
            }
            if (index === 22) assert(example.textContent.includes("Sample equipment loan"));
          }
          picker.selectedIndex = 23;
          picker.dispatchEvent(new Event("change"));
          assert(picker.value === "Unknown category" && byId("guide-detail").textContent.includes("Unclassified"));
          assert(byId("guide-example").hidden && !example.childElementCount);
          picker.selectedIndex = 22;
          picker.dispatchEvent(new Event("change"));
          toggle.click();
          toggle.click();
          assert(toggle.textContent === "Reveal example" && !example.textContent.includes("Sample equipment loan"));
          toggle.click();
          byId("guide-back").click();
          assert(!example.childElementCount && byId("guide-example").hidden);
          assert(document.activeElement === byId("open-guide") && !picker.options.length && !checks.textContent);
          assert(source.value === key && confirm.disabled);
          const count = byId("import-count");
          const all = byId("import-all");
          assert(count.textContent === "0 selected" && !all.hidden);
          all.click();
          assert(count.textContent === (one ? "3 selected" : "4 selected") &&
            choices().every(input => input.checked === (!one || input.value !== "5")) &&
            confirm.getAttribute("aria-describedby").includes("login-warning-7"));
          all.click();
          assert(confirm.disabled && choices().every(input => !input.checked));
          choices()[0].click();
          assert(!confirm.disabled && count.textContent === "1 selected");
          confirm.click();
          await waitFor(() => byId("detail-title").textContent === name + " sample note");
          assert(document.activeElement.dataset.item === byId("item-id").textContent);
          assert(byId("note-body").hidden);
          byId("reveal").click();
          await waitFor(() => byId("note-body").textContent === "Synthetic " + name + " note for this session only.");
          await openPreview(key);
          assert(confirm.disabled && choices().map(input => input.value).join() === "5,6,7");
          if (one) {
            const keep = byId("import-rows").querySelector("input[name=keep-both]");
            assert(choices()[0].disabled && !keep.checked && !byId("import-rows").textContent.includes("SAMPLE CARD"));
            keep.click();
            assert(!choices()[0].disabled && !choices()[0].checked && confirm.disabled);
          }
          choices()[1].click();
          choices()[0].click();
          assert(count.textContent === "2 selected" && !confirm.disabled);
          confirm.click();
          await waitFor(() => byId("detail-title").textContent === name + " sample card");
          assert(!fields.childElementCount && document.activeElement.dataset.item === byId("item-id").textContent);
          stage = "receipt";
          const review = byId("review-import");
          assert(!byId("receipt-banner").hidden && byId("receipt-summary").textContent === "2 added from " + name);
          review.click();
          const receipt = byId("receipt-dialog");
          await waitFor(() => receipt.open && document.activeElement === byId("receipt-reading"));
          const statuses = [...receipt.querySelectorAll(".receipt-outcome")].map(node => node.textContent);
          const prior = "Added earlier this session";
          assert(statuses.join() === [one ? prior : "Blocked", one ? "Blocked" : prior,
            "Blocked", "Blocked", "Added now", "Added now", "Not selected"].join());
          assert(receipt.textContent.includes(one ? "HOTP" : "TOTP") && receipt.textContent.includes("passkeys") &&
            !receipt.textContent.includes("session-") && !receipt.textContent.includes(name + " sample"));
          byId("receipt-close").click();
          assert(!receipt.open && document.activeElement === review && !byId("receipt-rows").childElementCount);
          stage = "import";
          reveal.click();
          await waitFor(() => fields.textContent.includes("000000000000" + (one ? "1405" : "2607")));
          if (one) {
            assert(byId("item-id").textContent !== original);
            rows().find(row => row.dataset.item === original).click();
            await waitFor(() => reveal.textContent === "Reveal note");
            reveal.click();
            await waitFor(() => byId("note-body").textContent === "Original fictional note");
          }
          const identity = rows().find(row => row.textContent.includes(name + " sample identity"));
          identity.click();
          await waitFor(() => byId("detail-title").textContent === name + " sample identity" && !reveal.hidden &&
            reveal.textContent === "Reveal identity details");
          assert(!fields.childElementCount);
          reveal.click();
          await waitFor(() => fields.textContent.includes((one ? "ada" : "robin") + "-sample@example.invalid"));
          await openPreview(key);
          const site = one ? "gallery" : "garden";
          const user = one ? "ada.sample" : "robin.sample";
          const warnings = byId("import-rows").querySelectorAll(".login-warning");
          assert(warnings.length === 2 && [...warnings].every(node =>
            node.textContent.includes("OTP") && node.textContent.includes("passkeys")));
          assert(confirm.disabled && choices().length === 1 && choices()[0].value === "7");
          assert(!byId("import-rows").textContent.includes(site) && !byId("import-rows").textContent.includes(user));
          choices()[0].click();
          confirm.click();
          await waitFor(() => byId("detail-title").textContent === "Sample " + site + " login");
          assert(!fields.childElementCount && !byId("login-mask").hidden && byId("otp-card").hidden &&
            !byId("edit-item").hidden && document.activeElement.dataset.item === byId("item-id").textContent);
          reveal.click();
          await waitFor(() => fields.childElementCount === 6);
          assert(!fields.querySelector("a, input") && fields.textContent.includes("https://" + site + ".example.invalid") &&
            fields.textContent.includes(user) && fields.lastElementChild.textContent === site + "-demo-only");
          await openPreview(key);
          assert(confirm.disabled && all.hidden && !count.textContent && !choices().length && byId("import-status").textContent.includes("All 4"));
          byId("import-close").click();
        }
        stage = "import";
        await openPreview("archive");
        const archiveRows = byId("import-rows");
        assert(confirm.disabled && archiveRows.textContent.includes("inactive item") &&
          !archiveRows.textContent.includes("Fictional travel plan"));
        archiveRows.querySelector('input[type="radio"][value="2"]').click();
        confirm.click();
        await waitFor(() => byId("detail-title").textContent === "Fictional travel plan" && !byId("reveal").disabled);
        assert(byId("note-body").hidden && !byId("note-body").textContent);
        byId("reveal").click();
        await waitFor(() => byId("note-body").textContent === "South route via the gardens.");
        await openPreview("archive");
        assert(archiveRows.querySelector('input[type="radio"]').disabled);
        archiveRows.querySelector('input[name="keep-both"]').click();
        archiveRows.querySelector('input[type="radio"]').click();
        confirm.click();
        await waitFor(() => byId("detail-title").textContent === "Fictional travel plan" && !byId("reveal").disabled);
        assert(byId("note-body").hidden && !byId("note-body").textContent);
        byId("reveal").click();
        await waitFor(() => byId("note-body").textContent === "North route via the lighthouse.");
        archiveReadback = true;
        await openPreview("archive");
        assert(archiveRows.textContent.includes("Password history cannot transfer") &&
          !archiveRows.textContent.includes("guest.sample") && !archiveRows.textContent.includes("lodge-demo-only") &&
          archiveRows.querySelectorAll('input[type="radio"]').length === 1);
        archiveRows.querySelector('input[type="radio"][value="4"]').click();
        assert(!confirm.disabled && !byId("import-limit").hidden);
        confirm.click();
        await waitFor(() => byId("detail-title").textContent === "Fictional lodge Login" && !reveal.disabled);
        assert(!fields.childElementCount && !byId("login-mask").hidden && byId("otp-card").hidden &&
          document.activeElement.dataset.item === byId("item-id").textContent);
        reveal.click();
        await waitFor(() => fields.childElementCount === 6);
        const loginValues = [...fields.querySelectorAll("dd")].map(field => field.textContent);
        assert(!fields.querySelector("a, input") && loginValues.length === 3 &&
          loginValues[0] === "https://lodge.example.invalid" && loginValues[1] === "guest.sample" &&
          loginValues[2] === "lodge-demo-only");
        byId("review-import").click();
        await waitFor(() => byId("receipt-dialog").open);
        assert(!fields.childElementCount && byId("receipt-rows").childElementCount === 5 &&
          !byId("receipt-dialog").textContent.includes("lodge-demo-only"));
        byId("receipt-close").click();
        const archiveId = byId("item-id").textContent;
        assert(archiveId.startsWith("session-record-"));
        await edit();
        assert(byId("draft-website").value === "lodge" && byId("draft-username").value === "guest.sample" &&
          secret.type === "password" && secret.value === "lodge-demo-only");
        stage = "lock";
        const beforeDraftLock = lockEvents;
        expectedLocks = undefined;
        key(document.activeElement, "Escape");
        await waitFor(() => locked() && !byId("unlock").disabled && lockEvents > beforeDraftLock);
        assert(!byId("composer").open && draftEmpty() && !fields.childElementCount);
        await open();
        assert(rows().every(row => row.dataset.item !== archiveId));
        archiveLogin = true;
      }
      byId("new-note").click();
      assert(!fields.childElementCount);
      byId("draft-note").value = "Discard this draft";
      chooseType("identity");
      assert(!byId("draft-note").value);
      byId("draft-alias").value = "discard";
      chooseType("sample_password");
      assert(!byId("draft-alias").value);
      secret.value = "discard";
      openGenerator.click();
      generate.click();
      await waitFor(() => !use.disabled);
    }

    stage = "lock";
    // The IPC resolution can enable Unlock before demo-locked is delivered.
    // Consume this event before taking the later stale-token event baseline.
    const beforeEscape = lockEvents;
    expectedLocks = undefined;
    key(document.activeElement, "Escape");
    await waitFor(() => locked() && !byId("unlock").disabled && lockEvents > beforeEscape);

    assert(!byId("composer").open && draftEmpty());
    if (!live) assert(byId("generator").hidden && byId("use-generated").disabled && !byId("generation-status").textContent);
    stage = "stale unlock";
    // Exercise an actual, formerly authorized identifier through the same
    // bridge without adding token access to the renderer or smoke IPC.
    const { session } = await core.invoke("demo_unlock", live ? new TextEncoder().encode(marker) : undefined);
    if (!live) {
      const afterLock = await core.invoke("demo_search", { session, query: "session item" });
      assert(afterLock.length === 0);
      const fresh = await core.invoke("demo_search", { session, query: "" });
      assert(fresh.length === initialCount && fresh.every(row => !addedRecords.includes(row.id)));
      if (importing) {
        stage = "stale preview";
        assert((await core.invoke("demo_search", { session, query: "sample note" })).length === 0);
        assert((await core.invoke("demo_search", { session, query: "Fictional travel plan" })).length === 0);
        assert((await core.invoke("demo_search", { session, query: "Fictional lodge Login" })).length === 0);
        for (const source of ["one_password", "bitwarden", "archive"]) {
          const preview = await core.invoke("demo_import_preview", { session, source });
          assert(preview.rows.length === (source === "archive" ? 5 : 7) && preview.rows.every(row => row.imported === false));
          if (source === "archive") archiveCleared = true;
        }
      }
    }
    stage = "stale select";
    const stale = { session, id: first };
    await core.invoke("demo_search", { session, query: "Shared" });
    await core.invoke("demo_select", stale);
    stage = "stale lock";
    const beforeLock = lockEvents;
    await core.invoke("demo_lock", { session });
    await waitFor(() => lockEvents > beforeLock);
    stage = "stale access";
    const expectDenied = async () => {
      try {
        await core.invoke("demo_reveal", stale);
      } catch (error) {
        assert(error === "Native demo command denied");
        return;
      }
      throw new Error("stale session accepted");
    };
    await expectDenied();

    stage = "stale reopen";
    await open();
    stage = "stale access";
    await expectDenied();

    stage = "focus loss";
    expectedLocks = undefined;
    report("hide");
    await waitFor(() => focusLost && locked());
    report(archiveReadback && archiveCleared && archiveLogin ? "archive login passed" : "passed");
  } catch {
    if (expectedLocks !== undefined) {
      if (!focused()) stage = "unexpected blur";
      else if (lockEvents !== expectedLocks) stage = "unexpected lock";
    }
    report(`failed ${stage}`);
  }
})();
