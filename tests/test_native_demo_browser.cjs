const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");

const playwright = process.env.PLAYWRIGHT_MODULE;
const assets = path.join(__dirname, "../dev/native-demo");
const files = {
  "/": ["index.html", "text/html"],
  "/app.js": ["app.js", "text/javascript"],
  "/deephatch-icon.png": ["deephatch-icon.png", "image/png"],
  "/coast.webp": ["coast.webp", "image/webp"],
  "/style.css": ["style.css", "text/css"],
};

test("packaged renderer supports keyboard selection and clears the DOM on lock", { skip: !playwright }, async () => {
  const { chromium } = require(playwright);
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 860, height: 580 } });
    const page = await context.newPage();
    const ax = await context.newCDPSession(page);
    await ax.send("Accessibility.enable");
    async function checkDescription(name, description) {
      const { nodes } = await ax.send("Accessibility.getFullAXTree");
      const buttons = nodes.filter(node => !node.ignored && node.role.value === "button" &&
        node.properties?.some(p => p.name === "focused" && p.value.value));
      assert.deepEqual(buttons.map(node => [node.name.value, node.description?.value]), [[name, description]]);
    }
    const unexpectedRequests = [];
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) {
        unexpectedRequests.push(url.pathname);
        return route.abort();
      }
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    await page.addInitScript(() => {
      window.__DEEPHATCH_SAMPLE_NOTES__ = true;
      const rows = [
        { id: "synthetic-note-north", title: "Shared title", kind: "secure_note" },
        { id: "synthetic-note-south", title: "Shared title", kind: "secure_note" },
        { id: "synthetic-card", title: "Sample card", kind: "card" },
        { id: "synthetic-note-unicode", title: "Café 東京 🐣", kind: "secure_note" },
        { id: "synthetic-identity", title: "Sample identity", kind: "identity" },
        { id: "synthetic-login", title: "Sample login", kind: "sample_login" },
      ];
      let selected;
      let resolveReveal;
      const ipc = window.fixture = { commands: [], holdReveal: false, release: () => resolveReveal?.() };
      // Replace both Web APIs before the app loads. Never touch a real clipboard.
      ipc.clipboard = [];
      const blocked = method => () => { ipc.clipboard.push(method); return false; };
      Object.defineProperty(navigator, "clipboard", { value: {
        read: blocked("read"), readText: blocked("readText"),
        write: blocked("write"), writeText: blocked("writeText"),
      } });
      document.execCommand = blocked("execCommand");
      window.__TAURI__ = {
        event: { listen: async () => {} },
        core: { async invoke(command, fields) {
          ipc.commands.push(command);
          if (command === "demo_unlock") return { session: "synthetic-session" };
          if (command === "demo_search") {
            return rows.filter(row => row.title.toLowerCase().includes(fields.query.toLowerCase()));
          }
          if (command === "demo_select") selected = rows.find(row => row.id === fields.id);
          if (command === "demo_reveal") {
            if (selected.kind === "sample_login") {
              return { ...selected, note: "", fields: [
                { label: "Website", value: "https://demo.invalid" },
                { label: "Username", value: "sample-user" },
                { label: "Password", value: "sample-pass" },
              ] };
            }
            const detail = selected.kind === "secure_note"
              ? { ...selected, note: "Synthetic detail for " + selected.id, fields: [] }
              : { ...selected, note: "", fields: selected.kind === "card"
                ? [{ label: "Holder", value: "<b>Sample name</b>" }] : [] };
            if (ipc.holdReveal) await new Promise(resolve => { resolveReveal = resolve; });
            return detail;
          }
          if (command === "demo_lock") {
            selected = null;
            if (ipc.holdLock) await new Promise((_, reject) => { ipc.failLock = () => reject(new Error()); });
          }
        } },
      };
    });

    await page.goto("https://native-demo.test/");
    const query = page.getByRole("searchbox", { name: "Search item titles" });
    const open = page.getByRole("button", { name: "Unlock sample vault" });
    const focused = page.locator(":focus");
    const reveal = page.getByRole("button", { name: "Reveal note" });
    const list = page.getByRole("list", { name: "Vault items" });
    // Only exercise app handlers. Native menu actions and manual text selection
    // are separate from Quick Access and must not touch the host in this test.
    async function checkCopyGestures(target) {
      const observed = await target.evaluate(async element => {
        const start = window.fixture.commands.length;
        for (const modifier of ["metaKey", "ctrlKey"]) {
          document.activeElement.dispatchEvent(new KeyboardEvent("keydown", {
            key: "c", code: "KeyC", [modifier]: true, bubbles: true, cancelable: true,
          }));
        }
        element.dispatchEvent(new MouseEvent("contextmenu", { button: 2, bubbles: true, cancelable: true }));
        const clipboardData = new DataTransfer();
        element.dispatchEvent(new ClipboardEvent("copy", { clipboardData, bubbles: true, cancelable: true }));
        await new Promise(resolve => setTimeout(resolve, 0));
        return { commands: window.fixture.commands.slice(start), types: [...clipboardData.types] };
      });
      assert.deepEqual(observed, { commands: [], types: [] });
      assert.deepEqual(await page.evaluate(() => window.fixture.clipboard), []);
    }
    await open.waitFor();
    await page.waitForFunction(() => document.activeElement?.id === "unlock");
    await page.locator("#settings").click();
    assert.equal(await focused.getAttribute("id"), "appearance");
    await page.keyboard.press("Escape");
    await page.locator("#settings-dialog").waitFor({ state: "hidden" });
    assert.equal(await focused.getAttribute("id"), "settings");
    await open.focus();
    await page.keyboard.press("Enter");
    await query.waitFor();
    await page.waitForFunction(() => document.activeElement?.id === "search");
    const filter = page.getByRole("combobox", { name: "Filter by type" });
    const types = page.getByRole("group", { name: "Common item types" });
    const shortcuts = [
      ["all items", ""], ["logins", "sample_login"], ["cards", "card"],
      ["identities", "identity"], ["notes", "secure_note"],
    ].map(([name, value]) => ({
      button: types.getByRole("button", { name: "Filter by " + name, exact: true }), value,
    }));
    const tabTo = async (target, key = "Tab") => {
      await page.keyboard.press(key);
      assert.equal(await target.evaluate(el => document.activeElement === el), true, String(target));
    };
    for (const { button, value } of shortcuts) {
      await tabTo(button);
      await page.keyboard.press("Space");
      assert.equal(await filter.inputValue(), value);
      assert.equal(await button.getAttribute("aria-pressed"), "true");
      assert.equal(await types.getByRole("button", { pressed: true }).count(), 1);
    }
    await tabTo(filter);
    for (const { button } of shortcuts.slice().reverse()) await tabTo(button, "Shift+Tab");
    await tabTo(query, "Shift+Tab");

    const checkCompactOrder = async () => {
      assert.equal(await types.isHidden(), true);
      await query.focus();
      await tabTo(filter);
      await tabTo(query, "Shift+Tab");
    };
    await page.keyboard.press("Control+k");
    await checkCompactOrder();
    await page.getByRole("button", { name: "Back to vault" }).click();
    for (const scale of ["125", "150", "200", "100"]) {
      await page.locator("#settings").click();
      await page.locator("#scale").selectOption(scale);
      await page.locator("#settings-close").click();
      if (scale !== "100") await checkCompactOrder();
    }
    assert.equal(await types.isVisible(), true);
    const options = await filter.locator("option").allTextContents();
    assert.equal(options[0], "All types");
    assert.equal(options.length, 23);
    assert.deepEqual(options.slice(1).sort(), (await page.locator("#draft-kind option").allTextContents()).sort());
    await page.setViewportSize({ width: 320, height: 530 });
    await checkCompactOrder();
    await filter.selectOption("sample_social_security_number");
    await page.getByText("No items of this type.").waitFor();
    assert.equal(await page.locator("#item-count").textContent(), "0");
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
    await filter.press("Home");
    await filter.press("c");
    await list.getByText("Sample card").waitFor();
    assert.equal(await filter.inputValue(), "card");
    assert.equal(await filter.evaluate(el => document.activeElement === el), true);
    assert.equal(await list.getByRole("button").count(), 1);
    assert.equal(await page.locator("#item-count").textContent(), "1");
    assert.equal(await list.evaluate(el => el.clientHeight >= 43), true);
    await page.keyboard.press("Tab");
    assert.match(await focused.innerText(), /Sample card/);
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Reveal card details" }).click();
    await page.locator("#item-fields dd").waitFor();
    await filter.selectOption("secure_note");
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await list.getByText("synthetic-note-north").waitFor();
    await query.fill("card");
    await page.getByText("No matches. Change the type or search.").waitFor();
    assert.equal(await filter.inputValue(), "secure_note");
    await page.setViewportSize({ width: 860, height: 580 });
    await query.fill("");
    await page.keyboard.insertText("shared");
    await list.getByText("synthetic-note-south").waitFor();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    assert.match(await focused.innerText(), /synthetic-note-south/);
    await page.keyboard.press("Enter");
    await reveal.waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /Synthetic detail/);
    await page.keyboard.press("Tab");
    assert.equal(await focused.innerText(), "Reveal note");
    await checkDescription("Reveal note", "Shared title synthetic-note-south");
    await page.keyboard.press("Enter");
    await page.getByText("Synthetic detail for synthetic-note-south", { exact: true }).waitFor();
    await checkDescription("Hide note", "Shared title synthetic-note-south");
    await page.keyboard.press("Enter");
    assert.doesNotMatch(await page.locator("body").textContent(), /Synthetic detail/);

    await page.evaluate(() => { window.fixture.holdReveal = true; });
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Cancel reveal" }).waitFor();
    await checkDescription("Cancel reveal", "Shared title synthetic-note-south");
    await page.keyboard.press("Escape");
    await open.waitFor();
    await page.evaluate(() => window.fixture.release());
    assert.equal(await page.locator("#reveal").getAttribute("aria-describedby"), null);
    await page.waitForFunction(() => document.activeElement?.id === "unlock");
    assert.doesNotMatch(await page.locator("body").textContent(), /Shared title|Synthetic detail/);
    assert.equal(await page.locator("#search").inputValue(), "");
    assert.equal(await page.locator("#type-filter").inputValue(), "");

    await open.click();
    await page.evaluate(() => { window.fixture.holdReveal = false; });
    await query.fill("card");
    await list.getByText("Sample card").click();
    await page.getByRole("button", { name: "Reveal card details" }).waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /Sample name/);
    await page.keyboard.press("Tab");
    assert.equal(await focused.innerText(), "Reveal card details");
    await checkDescription("Reveal card details", "Sample card");
    await page.keyboard.press("Space");
    await page.getByText("<b>Sample name</b>", { exact: true }).waitFor();
    assert.equal(await page.locator("#item-fields b").count(), 0);
    assert.equal(await page.locator("#edit-item").isHidden(), true);
    await page.keyboard.press("Enter");
    assert.doesNotMatch(await page.locator("body").textContent(), /Sample name/);
    await page.keyboard.press("Enter");
    await page.locator("#item-fields dd").waitFor();
    await page.getByRole("button", { name: "New Item" }).click();
    assert.equal(await page.locator("#item-fields").textContent(), "");
    assert.equal(await page.locator("#note-body").textContent(), "");
    await page.getByRole("button", { name: "Cancel" }).click();
    await query.fill("identity");
    assert.equal(await page.locator("#reveal").getAttribute("aria-describedby"), null);
    assert.doesNotMatch(await page.locator("body").textContent(), /Sample name/);
    await list.getByText("Sample identity").click();
    await page.getByRole("button", { name: "Reveal identity details" }).click();
    await page.getByText("No identity details are available for this item.").waitFor();
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await query.fill("login");
    await list.getByText("Sample login").waitFor();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.locator("#login-mask").waitFor();
    assert.equal(await page.locator("#otp-card").isHidden(), true);
    assert.equal(await page.locator("#edit-item").isHidden(), true);
    const hiddenLogin = async () => {
      assert.doesNotMatch(await page.locator("body").textContent(), /demo\.invalid|sample-user|sample-pass/);
      assert.doesNotMatch(await page.locator("body").ariaSnapshot(), /demo\.invalid|sample-user|sample-pass/);
    };
    await hiddenLogin();
    await page.keyboard.press("Tab");
    assert.equal(await focused.innerText(), "Reveal login and password");
    await page.keyboard.press("Enter");
    await page.getByText("sample-pass", { exact: true }).waitFor();
    assert.equal(await page.locator("#item-fields a, #item-fields input").count(), 0);
    assert.deepEqual(await page.locator("#item-fields dd").allTextContents(),
      ["https://demo.invalid", "sample-user", "sample-pass"]);
    assert.equal(await focused.innerText(), "Hide login and password");
    await page.keyboard.press("Space");
    await hiddenLogin();
    await page.keyboard.press("Enter");
    await page.getByText("sample-pass", { exact: true }).waitFor();
    await query.fill("absent");
    await hiddenLogin();
    await page.getByText("No items match this search.").waitFor();
    await page.setViewportSize({ width: 450, height: 650 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 450);
    await page.locator("#clear-search").click();
    assert.equal(await focused.getAttribute("id"), "search");
    await query.fill("shared");
    const south = page.locator('[data-item="synthetic-note-south"]');
    await south.click();
    await reveal.click();
    await page.locator("#settings").click();
    assert.equal(await focused.getAttribute("id"), "appearance");
    assert.equal(await page.locator("#note-body").textContent(), "");
    for (const mode of ["light", "system", "dark"]) {
      await page.locator("#appearance").selectOption(mode);
      assert.equal(await page.locator("html").getAttribute("data-theme"), mode === "system" ? null : mode);
    }
    await page.locator("#scale").selectOption("150");
    await page.locator("#density").selectOption("comfortable");
    await page.locator("#density").selectOption("compact");
    await page.locator("#settings-close").click();
    assert.equal(await query.inputValue(), "shared");
    assert.equal(await south.getAttribute("aria-expanded"), "true");
    assert.equal(await page.locator("html[data-scale='150'][data-density=compact]").count(), 1);
    await page.keyboard.press("Control+k");
    assert.equal(await query.inputValue(), "");
    assert.equal(await page.locator("html[data-view=quick] #workspace > #detail").count(), 1);
    await query.fill("shared");
    await south.waitFor();
    await query.press("Enter");
    assert.equal(await focused.getAttribute("data-item"), "synthetic-note-north");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.activeElement.id === "detail");
    await checkCopyGestures(page.locator("#detail"));
    assert.equal(await page.locator("#note-body").textContent(), "");
    await page.keyboard.press("ArrowUp");
    assert.equal(await focused.getAttribute("data-item"), "synthetic-note-south");
    await reveal.click();
    await page.getByText("Synthetic detail for synthetic-note-south", { exact: true }).waitFor();
    const body = page.locator("#note-body");
    await body.evaluate(node => window.getSelection().selectAllChildren(node));
    assert.equal(await page.evaluate(() => window.getSelection().toString()), "Synthetic detail for synthetic-note-south");
    await checkCopyGestures(body);
    await page.getByRole("button", { name: "View in vault" }).click();
    assert.equal(await page.evaluate(() => window.getSelection().toString()), "");
    assert.equal(await focused.getAttribute("data-item"), "synthetic-note-south");
    assert.equal(await page.locator("#items [data-item=synthetic-note-south] + #detail").count(), 1);
    assert.equal(await page.locator("#note-body").textContent(), "");
    await page.locator("#settings").click();
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    assert.equal(await page.locator("#settings-dialog").isHidden(), true);
    await open.waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /Sample card|Shared title/);

    await open.click();
    await query.waitFor();
    await page.keyboard.press("Control+k");
    await query.fill("shared");
    await south.click();
    await reveal.click();
    await page.getByText("Synthetic detail for synthetic-note-south", { exact: true }).waitFor();
    await page.setViewportSize({ width: 320, height: 568 });
    await body.evaluate(node => window.getSelection().selectAllChildren(node));
    assert.equal(await page.evaluate(() => window.getSelection().toString()), "Synthetic detail for synthetic-note-south");
    await page.evaluate(() => { window.fixture.holdLock = true; });
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => typeof window.fixture.failLock === "function");
    assert.equal(await focused.getAttribute("id"), "gate-status");
    assert.equal(await focused.innerText(), "Locking…");
    assert.equal(await page.evaluate(() => window.getSelection().toString()), "");
    await checkCopyGestures(focused);
    assert.equal(await open.isDisabled(), true);
    assert.equal(await page.locator("#search").inputValue(), "");
    assert.equal(await page.locator("html").getAttribute("data-view"), "vault");
    assert.doesNotMatch(await page.locator("body").textContent(), /Shared title|Synthetic detail/);
    await page.evaluate(() => window.fixture.failLock());
    await page.getByText("Native lock could not be confirmed. Close and reopen this window.").waitFor();
    assert.equal(await focused.getAttribute("id"), "gate-status");
    assert.equal(await open.isDisabled(), true);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Control+k");
    assert.equal(await page.locator("#workspace").isHidden(), true);
    assert.equal(await focused.getAttribute("id"), "gate-status");
    await page.keyboard.press("Shift+Tab");
    assert.equal(await focused.getAttribute("id"), "settings");
    await checkCopyGestures(focused);
    assert.deepEqual(await page.evaluate(() => [...new Set(window.fixture.commands)].sort()),
      ["demo_lock", "demo_reveal", "demo_search", "demo_select", "demo_unlock"]);
    assert.deepEqual(unexpectedRequests, []);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});

test("local login clears input on blur, failure, pending lock and successful unlock", { skip: !playwright }, async () => {
  const { chromium } = require(playwright);
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ offline: true, viewport: { width: 450, height: 540 } });
    page.setDefaultTimeout(4000);
    const errors = [];
    page.on("pageerror", () => errors.push("page error"));
    page.on("console", event => { if (event.text().includes("fake-test")) errors.push("log"); });
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) return route.abort();
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    await page.addInitScript(() => {
      window.__DEEPHATCH_LOCAL__ = true;
      window.__DEEPHATCH_IMPORT__ = true;
      window.__DEEPHATCH_SAMPLE_NOTES__ = true; // A conflicting hint must never enable live creation.
      window.__DEEPHATCH_QUICK__ = "Shortcut unavailable";
      window.attempts = 0;
      window.__TAURI__ = {
        event: { listen: async (name, callback) => {
          if (name === "demo-locked") window.revoke = callback;
          if (name === "quick-access") window.quick = callback;
        } },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") {
            window.attempts++;
            window.bytes = fields;
            if (!(fields instanceof Uint8Array) || new TextDecoder().decode(fields) !== "fake-test") {
              throw new Error("fake-test internal error");
            }
            if (window.attempts === 2) {
              await new Promise(resolve => { window.resume = resolve; });
            }
            return { session: "synthetic" };
          }
          if (command === "demo_search" && fields.query === "login") {
            return ["synced_login","login"].map(kind => ({ id: kind, title: "Duplicate", kind }));
          }
          if (command === "demo_search") return ["card", "identity"]
            .filter(kind => kind === fields.query)
            .map(kind => ({ id: kind, title: "Local " + kind, kind }));
          if (command === "demo_reveal") {
            if (fields.id === "synced_login") return { id: fields.id, title: "Duplicate", kind: fields.id,
              note: "", fields: [{ label: "Website", value: "<a href='https://example.invalid/'>Site</a>" },
                { label: "Username", value: "first-user" }, { label: "Password", value: "first-secret" }] };
            if (window.failReveal) throw new Error("private failure");
            const kind = fields.id;
            return { id: kind, title: "Local " + kind, kind, fields: [], note: "" };
          }
        } },
      };
    });
    await page.goto("https://native-demo.test/");
    const password = page.getByLabel("Sample password", { exact: true });
    const status = page.locator("#gate-status");
    await page.waitForFunction(() => document.activeElement?.id === "password");
    assert.equal(await page.locator("#quick-hint").textContent(), "Shortcut unavailable");
    await page.evaluate(() => window.quick());
    assert.equal(await page.evaluate(() => window.attempts), 0);
    assert.equal(await page.locator("#type-filter").count(), 0);
    assert.equal(await password.getAttribute("type"), "password");
    assert.equal(await password.getAttribute("autocomplete"), "off");
    assert.equal(await page.locator('#draft-kind option[value="sample_password"], #draft-password, #structured-draft, #draft-kind optgroup').count(), 0);
    await password.fill("old");
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    assert.equal(await password.inputValue(), "");
    await password.fill("old");
    await page.evaluate(() => window.revoke());
    assert.equal(await password.inputValue(), "");
    await password.press("Enter");
    assert.equal(await page.evaluate(() => window.attempts), 0);
    await password.fill("incorrect");
    await password.press("Enter");
    await page.waitForFunction(() => document.querySelector("#gate-status").textContent.includes("Couldn’t unlock"));
    assert.doesNotMatch(await status.textContent(), /fake-test|internal/);
    assert.equal(await password.inputValue(), "");
    assert.equal(await page.evaluate(() => window.bytes.every(byte => byte === 0)), true);
    await password.fill("fake-test");
    await password.press("Enter");
    await page.waitForFunction(() => typeof window.resume === "function");
    assert.equal(await password.inputValue(), "");
    await page.keyboard.press("Escape");
    assert.equal(await page.evaluate(() => window.bytes.every(byte => byte === 0)), true);
    await page.evaluate(() => window.resume());
    await password.waitFor();
    assert.equal(await page.locator("#workspace").isHidden(), true);
    await password.fill("fake-test");
    await page.locator("#unlock").click();
    await page.locator("#search").waitFor();
    assert.equal(await page.locator("#new-note").isHidden(), true);
    assert.equal(await page.locator("#sample-import").isHidden(), true);
    await page.locator("#search").fill("previous");
    await page.keyboard.press("Meta+k");
    assert.equal(await page.locator("#search").inputValue(), "");
    await page.locator("#search").fill("old");
    await page.evaluate(() => window.quick());
    assert.equal(await page.locator("#search").inputValue(), "");
    assert.equal(await page.evaluate(() => document.activeElement?.id), "search");
    assert.equal(await password.inputValue(), "");
    await page.setViewportSize({ width: 320, height: 568 });
    const detail = page.locator("#note-status");
    for (const kind of ["card", "identity"]) {
      const message = "No supported " + kind + " fields were returned. Open DeepHatch Native Demo for filled examples.";
      await page.locator("#search").fill(kind);
      await page.locator("#items button[data-item]").waitFor();
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Enter");
      const reveal = page.getByRole("button", { name: "Reveal " + kind + " details" });
      await reveal.waitFor();
      assert.equal(await detail.textContent(), "Details are hidden.");
      await page.evaluate(() => { window.failReveal = true; });
      await reveal.press("Enter");
      assert.equal(await detail.textContent(), "Couldn’t reveal the " + kind + " details. Try again.");
      assert.equal(await reveal.getAttribute("aria-expanded"), "false");
      await page.evaluate(() => { window.failReveal = false; });
      await reveal.press("Space");
      assert.equal(await detail.textContent(), message);
      assert.equal(await detail.getAttribute("role"), "status");
      assert.equal(await detail.isVisible(), true);
      assert.equal(await page.locator("#item-fields").innerHTML(), "");
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
      assert.ok(await detail.evaluate(el => el.scrollWidth <= el.clientWidth));
      await page.keyboard.press("Enter");
      assert.equal(await detail.textContent(), "Details are hidden.");
      await reveal.press("Space");
      assert.equal(await detail.textContent(), message);
    }
    await page.locator("#search").fill("login");
    await page.locator('[data-item="login"]').waitFor();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    const revealLogin = page.getByRole("button", { name: "Reveal login and password" });
    await revealLogin.waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /first-secret|first-user/);
    await revealLogin.press("Enter");
    const values = page.locator("#item-fields");
    assert.match(await values.textContent(), /first-secret/);
    assert.match(await values.textContent(), /<a href=/);
    assert.equal(await values.locator("a").count(), 0);
    await page.keyboard.press("Space");
    assert.equal(await values.textContent(), "");
    await page.locator('[data-item="login"]').press("Enter");
    await page.getByText("This Login is unavailable in the read-only client.").waitFor();
    assert.equal(await page.locator("#reveal").isVisible(), false);
    await page.locator('[data-item="synced_login"]').press("Enter");
    await revealLogin.press("Space");
    await page.keyboard.press("Escape");
    await password.waitFor();
    assert.equal(await values.textContent(), "");
    assert.equal(await password.inputValue(), "");
    assert.equal(await detail.textContent(), "");
    assert.doesNotMatch(await page.locator("body").textContent(), /filled examples|private failure/);
    await page.setViewportSize({ width: 450, height: 540 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 450);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});

test("local renderer exposes keyboard focus and revocation in Chromium's accessibility tree",
  { skip: !playwright }, async () => {
    const browser = await require(playwright).chromium.launch();
    try {
      const context = await browser.newContext({ offline: true });
      const page = await context.newPage();
      page.setDefaultTimeout(4000);
      const unexpected = [];
      page.on("pageerror", error => unexpected.push(error.message));
      await page.route("**/*", route => {
        const url = new URL(route.request().url());
        const asset = files[url.pathname];
        if (url.origin !== "https://native-demo.test" || !asset) {
          unexpected.push(url.pathname);
          return route.abort();
        }
        return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
      });
      await page.addInitScript(() => {
        window.__DEEPHATCH_LOCAL__ = true;
        window.__DEEPHATCH_QUICK__ = "Shortcut unavailable";
        let failed = false;
        window.__TAURI__ = {
          event: { listen: async (name, callback) => {
            if (name === "demo-locked") window.revoke = callback;
          } },
          core: { async invoke(command, fields) {
            if (command === "demo_unlock") {
              await new Promise(resolve => { window.resume = resolve; });
              return { session: "synthetic-session" };
            }
            if (command === "demo_search") {
              if (!failed) {
                failed = true;
                throw new Error("private IPC failure");
              }
              if (fields.query === "person") return [{ id: "person", title: "Example", kind: "identity" }];
              if (fields.query) return [];
              return ["north", "south"].map(id => ({ id, title: "Twin", kind: "secure_note" }));
            }
            if (command === "demo_reveal") {
              if (fields.id === "person") return {
                id: "person", title: "Example", kind: "identity", note: "",
                fields: [{ label: "Name", value: "Example Person" }],
              };
              return { id: fields.id, title: "Twin", kind: "secure_note", fields: [], note: "Synthetic contents" };
            }
          } },
        };
      });
      const session = await context.newCDPSession(page);
      await session.send("Accessibility.enable");
      const property = (node, name) => node.properties?.find(p => p.name === name)?.value.value;
      async function tree() {
        const { nodes } = await session.send("Accessibility.getFullAXTree");
        const exposed = nodes.filter(node => !node.ignored);
        assert.doesNotMatch(JSON.stringify(exposed), /private IPC failure|synthetic-session|fixture-password/);
        return exposed;
      }
      async function focused(role, name) {
        const active = (await tree()).filter(node => property(node, "focused") && node.role.value !== "RootWebArea");
        assert.deepEqual(active.map(node => [node.role.value, node.name.value]), [[role, name]]);
        return active[0];
      }
      const press = key => page.keyboard.press(key);
      await page.goto("https://native-demo.test/");
      await page.waitForFunction(() => document.activeElement.id === "password");
      const password = await focused("textbox", "Sample password");
      assert.match(password.description.value, /generated sample password/);
      await page.keyboard.insertText("fixture-password");
      await focused("textbox", "Sample password");
      await press("Enter");
      await page.waitForFunction(() => typeof window.resume === "function");
      const lock = await focused("button", "Lock");
      assert.match(lock.description.value, /Syncing local vault/);
      assert.equal(property(lock, "keyshortcuts"), "Escape");
      await page.evaluate(() => window.resume());
      await page.getByRole("button", { name: "Retry search" }).waitFor();
      const search = await focused("searchbox", "Search item titles");
      assert.match(search.description.value, /Down Arrow.*Enter/);
      const failedSearch = await tree();
      const error = failedSearch.find(node => node.name.value === "Couldn’t load vault items.");
      const status = failedSearch.find(node => node.nodeId === error.parentId);
      assert.equal(status.role.value, "status");
      assert.equal(property(status, "live"), "polite");
      await press("Tab");
      await focused("button", "Retry search");
      await press("Enter");
      await page.getByText("2 results").waitFor();
      await focused("searchbox", "Search item titles");
      await page.keyboard.insertText("absent");
      await page.getByText("No items match this search.").waitFor();
      assert.doesNotMatch(JSON.stringify(await tree()), /Twin/);
      await press("Home");
      await press("Shift+End");
      await press("Backspace");
      await page.getByText("2 results").waitFor();
      await press("ArrowDown");
      await focused("button", "Twin Secure note north");
      await press("End");
      const south = await focused("button", "Twin Secure note south");
      assert.equal(property(south, "pressed"), "false");
      await press("Enter");
      await page.getByRole("button", { name: "Reveal note" }).waitFor();
      assert.equal(property(await focused("button", "Twin Secure note south"), "pressed"), "true");
      await press("Tab");
      assert.equal(property(await focused("button", "Reveal note"), "expanded"), false);
      assert.equal((await focused("button", "Reveal note")).description, undefined);
      assert.doesNotMatch(JSON.stringify(await tree()), /Synthetic contents/);
      await press("Space");
      await page.getByText("Synthetic contents").waitFor();
      assert.equal(property(await focused("button", "Hide note"), "expanded"), true);
      const revealed = await tree();
      const detail = revealed.find(node => node.name.value === "Synthetic contents");
      assert.equal(detail.role.value, "StaticText");
      for (let node = detail; node; node = revealed.find(parent => parent.nodeId === node.parentId)) {
        assert.equal(property(node, "live"), undefined);
      }
      await press("Space");
      assert.doesNotMatch(JSON.stringify(await tree()), /Synthetic contents/);
      await press("Shift+Tab");
      await focused("button", "Twin Secure note south");
      await press("Tab");
      await press("Enter");
      await page.getByText("Synthetic contents").waitFor();
      await press("Control+f");
      await page.keyboard.insertText("person");
      await page.getByText("1 result").waitFor();
      await press("ArrowDown");
      await press("Enter");
      await page.getByRole("button", { name: "Reveal identity details" }).waitFor();
      await press("Tab");
      assert.equal(property(await focused("button", "Reveal identity details"), "expanded"), false);
      assert.doesNotMatch(JSON.stringify(await tree()), /Example Person|Synthetic contents/);
      await press("Enter");
      await page.getByText("Example Person").waitFor();
      assert.equal(property(await focused("button", "Hide identity details"), "expanded"), true);
      const identity = await tree();
      const value = identity.find(node => node.name.value === "Example Person");
      assert.equal(value.role.value, "StaticText");
      for (let node = value; node; node = identity.find(parent => parent.nodeId === node.parentId)) {
        assert.equal(property(node, "live"), undefined);
      }
      await press("Space");
      assert.doesNotMatch(JSON.stringify(await tree()), /Example Person/);
      await press("Enter");
      await page.getByText("Example Person").waitFor();
      await page.evaluate(() => window.revoke({ payload: "timeout" }));
      assert.equal(await page.locator("#item-fields").textContent(), "");
      const locked = await focused("textbox", "Sample password");
      assert.match(locked.description.value, /locked after inactivity/);
      assert.doesNotMatch(JSON.stringify(await tree()), /Twin|Example Person|Synthetic contents|Search item titles|Hide note/);
      assert.deepEqual(unexpected, []);
    } finally {
      await browser.close();
    }
  });

test("sample item composer validates, selects, masks and purges on lock", { skip: !playwright }, async () => {
  const browser = await require(playwright).chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 450, height: 540 } });
    const page = await context.newPage();
    page.setDefaultTimeout(3500);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) {
        errors.push(url.pathname);
        return route.abort();
      }
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    await page.addInitScript(() => {
      window.__DEEPHATCH_SAMPLE_NOTES__ = true;
      let saved, copy;
      window.noteWrites = [];
      window.creates = 0;
      window.removed = 0;
      let revision;
      window.__TAURI__ = {
        event: { listen: async () => {} },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") return { session: "sample" };
          if (command === "demo_lock") saved = copy = undefined;
          if (["demo_update_item", "demo_copy_note", "demo_create_note"].includes(command)) {
            window.noteWrites.push(command);
          }
          if (command === "demo_generate_password") {
            if (fields.session !== "sample") throw new Error("bad scope");
            if (fields.mode === "passphrase") return Array(fields.words).fill("garden").join("-");
            const start = "Ab" + (fields.digits ? "2" : "") + (fields.symbols ? "!" : "");
            return start.padEnd(fields.length, "c");
          }
          if (command === "demo_begin_edit") {
            revision = "c".repeat(32);
            return { revision, title: saved.title, kind: saved.kind, ...(saved.record
              ? { record: { ...saved.record } } : { note: saved.note }) };
          }
          if (command === "demo_copy_note") {
            if (!revision || fields.revision !== revision || fields.id !== saved.id ||
                fields.session !== "sample" || saved.kind !== "secure_note" || copy) throw new Error("invalid copy");
            revision = null;
            copy = { title: fields.title, note: fields.note, id: "session-note-" + "e".repeat(32), kind: saved.kind };
            return copy.id;
          }
          if (["demo_update_item", "demo_cancel_edit", "demo_delete_item"].includes(command)) {
            if (!revision || fields.revision !== revision || fields.id !== saved.id) throw new Error("stale");
            revision = null;
            if (command === "demo_cancel_edit") return null;
            if (command === "demo_delete_item") {
              if (fields.confirm !== true) throw new Error("unconfirmed");
              window.removed++;
              saved = undefined;
              return null;
            }
            saved.title = fields.title;
            if (fields.record) saved.record = { ...fields.record };
            else saved.note = fields.note;
            return saved.id;
          }
          if (command === "demo_create_record") {
            window.creates++;
            const { kind, digits, alias } = fields.record;
            if (fields.title === "Wait") {
              window.waitingRecord = fields;
              await new Promise(resolve => { window.releaseRecord = resolve; });
              return "session-record-" + "1".repeat(32);
            }
            const field = kind === "card"
              ? { label: "Number", value: "000000000000" + digits }
              : { label: "Email", value: alias + "@example.invalid" };
            saved = { title: fields.title, kind, record: { ...fields.record }, id: "session-record-" + "a".repeat(32), note: "", fields: [field] };
            return saved.id;
          }
          if (command === "demo_create_note") {
            window.creates++;
            if (fields.title === "Delayed") {
              window.pending = fields;
              await new Promise(resolve => { window.finish = resolve; });
              return "session-note-" + "b".repeat(32);
            }
            saved = { ...fields, kind: "secure_note", id: "session-note-" + "a".repeat(32) };
            return saved.id;
          }
          if (command === "demo_search") return [saved, copy].filter(row => row?.title.includes(fields.query))
            .map(({ id, title, kind }) => ({ id, title, kind }));
          if (command === "demo_reveal" && fields.id === copy?.id) return { fields: [], ...copy };
          if (command === "demo_reveal" && fields.id === saved.id) {
            if (saved.kind === "sample_password") {
              const { title, kind, id, record } = saved;
              if (Object.keys(record).length !== 2) throw new Error("extra fields");
              return { title, kind, id, note: "", fields: [{ label: "Password", value: record.password }] };
            }
            if (saved.kind !== "sample_login") return { fields: [], ...saved };
            const { title, kind, id, record } = saved;
            return { title, kind, id, note: "", fields: [
              { label: "Website", value: "https://" + record.website + ".example.invalid" },
              { label: "Username", value: record.username },
              { label: "Password", value: record.password },
            ] };
          }
        } },
      };
    });
    await page.goto("https://native-demo.test/");
    const button = name => page.getByRole("button", { name, exact: true });
    const open = button("Unlock sample vault");
    const add = button("New Item");
    const submit = button("Add to sample vault");
    const title = page.getByLabel("Title", { exact: true });
    const note = page.getByLabel("Note", { exact: true });
    const draftGone = async () => assert.deepEqual(await page.evaluate(() =>
      ["draft-title", "draft-note"].map(id => document.getElementById(id).value)), ["", ""]);
    await open.click();
    await page.getByRole("searchbox").waitFor();
    assert.equal(await page.locator("#sample-import").isHidden(), true);
    for (const id of ["browse-all", "lock", "settings", "theme", "new-note"]) {
      await page.keyboard.press("Shift+Tab");
      assert.equal(await page.evaluate(() => document.activeElement.id), id);
    }
    assert.equal(await add.evaluate(element => element === document.activeElement), true);
    await page.keyboard.press("Enter");
    await page.getByRole("dialog", { name: "New Item" }).waitFor();
    assert.equal(await title.evaluate(element => element === document.activeElement), true);
    assert.equal(await button("Save as copy").isVisible(), false);
    await title.fill("é".repeat(65));
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /128/);
    await title.fill("Synthetic title");
    await note.fill(" ");
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /8,192/);
    await button("Cancel").click();
    await draftGone();
    assert.equal(await page.evaluate(() => window.creates), 0);
    const filter = page.locator("#type-filter");
    await filter.selectOption("card");
    await add.click();
    await title.fill("Synthetic title");
    await note.fill("Synthetic <b>contents</b>");
    await submit.click();
    const selected = button("Synthetic title Secure note");
    await button("Reveal note").waitFor();
    assert.equal(await selected.getAttribute("aria-pressed"), "true");
    assert.equal(await filter.inputValue(), "");
    await draftGone();
    assert.doesNotMatch(await page.locator("body").textContent(), /Synthetic <b>/);
    await button("Reveal note").click();
    await page.getByText("Synthetic <b>contents</b>", { exact: true }).waitFor();
    await filter.selectOption("secure_note");
    await selected.click();
    await button("Reveal note").click();
    await page.getByText("Synthetic <b>contents</b>", { exact: true }).waitFor();
    const edit = button("Edit item");
    const save = button("Save changes");
    const remove = button("Remove…");
    await page.keyboard.press("Tab");
    assert.equal(await edit.evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.activeElement.id === "draft-title" && !document.activeElement.readOnly);
    assert.equal(await note.inputValue(), "Synthetic <b>contents</b>");
    assert.equal(await page.locator("#note-body").textContent(), "");
    await title.fill("Edited title");
    await note.fill("Revised example");
    await save.press("Enter");
    await page.getByRole("heading", { name: "Edited title" }).waitFor();
    assert.equal(await filter.inputValue(), "");
    assert.equal(await page.locator("#items button[data-item][aria-pressed=true]").evaluate(el => el === document.activeElement), true);
    await draftGone();
    await filter.selectOption("secure_note");
    await button("Edited title Secure note").click();
    await button("Reveal note").click();
    await page.getByText("Revised example", { exact: true }).waitFor();
    await page.setViewportSize({ width: 320, height: 530 });
    await edit.click();
    const duplicate = button("Save as copy");
    await duplicate.waitFor();
    assert.equal(await title.evaluate(el => el.form === null), true);
    assert.equal(await duplicate.getAttribute("type"), "button");
    assert.equal(await save.getAttribute("type"), "button");
    await note.fill("New synthetic body");
    const enterWithoutSaving = async () => {
      await title.press("Enter");
      assert.deepEqual(await page.evaluate(() => window.noteWrites), ["demo_create_note", "demo_update_item"]);
      assert.equal(await title.evaluate(el => el === document.activeElement), true);
      assert.equal(await note.inputValue(), "New synthetic body");
    };
    await enterWithoutSaving();
    await title.fill("  EDITED TITLE  ");
    await duplicate.click();
    assert.match(await page.getByRole("alert").textContent(), /different title/);
    await enterWithoutSaving();
    assert.equal(await title.evaluate(el => el === document.activeElement), true);
    assert.equal(await duplicate.evaluate(el => el.getBoundingClientRect().bottom <= innerHeight), true);
    assert.equal(await page.getByRole("dialog").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    await title.fill("edited TITLE");
    assert.match(await page.locator("#compose-error").textContent(), /different title/);
    await title.fill("Practice copy");
    assert.equal(await page.locator("#compose-error").textContent(), "");
    await enterWithoutSaving();
    await note.focus();
    for (let step = 0; step < 3; step++) await page.keyboard.press("Tab");
    assert.equal(await duplicate.evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { name: "Practice copy" }).waitFor();
    assert.deepEqual(await page.evaluate(() => window.noteWrites), ["demo_create_note", "demo_update_item", "demo_copy_note"]);
    assert.equal(await page.locator("#items li").count(), 2);
    assert.equal(await button("Practice copy Secure note").evaluate(el => el === document.activeElement), true);
    await draftGone();
    assert.doesNotMatch(await page.locator("body").textContent(), /New synthetic body|Revised example/);
    await button("Reveal note").click();
    await page.getByText("New synthetic body", { exact: true }).waitFor();
    await button("Edited title Secure note").click();
    await page.getByRole("heading", { name: "Edited title" }).waitFor();
    await button("Reveal note").click();
    await page.getByText("Revised example", { exact: true }).waitFor();
    await page.setViewportSize({ width: 450, height: 540 });
    await edit.click();
    await note.fill("Discard on lock");
    await button("Remove…").click();
    await button("Keep editing").waitFor();
    await page.keyboard.press("Escape");
    await open.waitFor();
    await draftGone();
    assert.equal(await page.locator("#remove-help").textContent(), "");
    assert.doesNotMatch(await page.locator("body").textContent(), /Edited title|Revised example|Discard on lock|Practice copy|New synthetic body/);
    await open.click();
    await add.click();
    const type = page.getByLabel("Item type", { exact: true });
    const digits = page.getByLabel("Four digits");
    const alias = page.getByLabel("Email alias");
    const assertClean = async () => assert.equal(await page.locator("#composer input, #composer textarea")
      .evaluateAll(inputs => inputs.every(input => !input.value)), true);
    await title.fill("Example plastic");
    await type.selectOption("card");
    await page.getByLabel("Fictional cardholder").fill("Sample Name");
    await digits.fill("ab12");
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /four digits/);
    await digits.fill("12345");
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /four digits/);
    await digits.fill("0123");
    await page.getByLabel("Month (MM)").fill("13");
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /01 to 12/);
    await page.getByLabel("Month (MM)").fill("08");
    await page.getByLabel("Year (YYYY)").fill("2031");
    await submit.click();
    await button("Reveal card details").waitFor();
    await assertClean();
    assert.doesNotMatch(await page.locator("body").textContent(), /0000000000000123/);
    await button("Reveal card details").click();
    await page.getByText("0000000000000123", { exact: true }).waitFor();
    await edit.click();
    await remove.waitFor();
    assert.equal(await duplicate.isVisible(), false);
    assert.equal(await digits.inputValue(), "0123");
    assert.equal(await type.isDisabled(), true);
    await digits.fill("1");
    await save.click();
    assert.match(await page.getByRole("alert").textContent(), /four digits/);
    await button("Cancel").click();
    await page.waitForFunction(() => document.activeElement.id === "edit-item");
    await assertClean();
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await add.click();
    await type.selectOption("card");
    await digits.fill("4321");
    await type.selectOption("identity");
    await assertClean();
    await title.fill("Fictional contact");
    await page.getByLabel("First name").fill("Test");
    await page.getByLabel("Last name").fill("Example");
    await alias.fill("bad@host");
    await submit.click();
    assert.match(await page.getByRole("alert").textContent(), /alias/);
    await alias.fill("invented");
    await submit.click();
    await button("Reveal identity details").waitFor();
    await assertClean();
    assert.doesNotMatch(await page.locator("body").textContent(), /invented@example.invalid/);
    await button("Reveal identity details").click();
    await page.getByText("invented@example.invalid", { exact: true }).waitFor();
    await edit.click();
    await remove.click();
    assert.equal(await button("Keep editing").evaluate(el => el === document.activeElement), true);
    assert.equal(await page.getByRole("dialog").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    await page.keyboard.press("Enter");
    assert.equal(await alias.inputValue(), "invented");
    assert.equal(await page.evaluate(() => window.removed), 0);
    await remove.click();
    await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.activeElement.id === "search" && window.removed === 1);
    await assertClean();
    assert.equal(await page.locator("#items li").count(), 0);
    assert.doesNotMatch(await page.locator("body").textContent(), /Fictional contact|invented@example.invalid/);

    await add.click();
    await type.selectOption("sample_login");
    const site = page.getByLabel("Site name", { exact: true });
    const user = page.getByLabel("Fictional username");
    const secret = page.getByLabel("Fictional password");
    for (const input of [site, user, secret]) {
      assert.equal(await input.evaluate(el => !el.form && !el.name && !el.spellcheck && el.autocomplete === "off"), true);
    }
    assert.equal(await secret.getAttribute("type"), "password");
    await secret.fill("temporary");
    await page.setViewportSize({ width: 320, height: 530 });
    const generator = button("Generate password");
    const use = button("Use");
    await page.keyboard.press("Tab");
    assert.equal(await generator.evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Enter");
    assert.equal(await button("Close generator").getAttribute("aria-expanded"), "true");
    const mode = page.getByRole("combobox", { name: "Style" });
    assert.equal(await mode.evaluate(el => el === document.activeElement), true);
    assert.equal(await page.getByRole("combobox", { name: "Length" }).inputValue(), "24");
    assert.equal(await use.isDisabled(), true);
    for (let i = 0; i < 4; i++) await page.keyboard.press("Tab");
    assert.equal(await button("Generate").evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Enter");
    await button("Regenerate").waitFor();
    assert.equal(await secret.inputValue(), "temporary");
    assert.doesNotMatch(await page.locator("body").textContent(), /Ab2!c/);
    assert.equal(await page.locator("#draft-content").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    await page.keyboard.press("Enter");
    await button("Regenerate").waitFor();
    await page.keyboard.press("Tab");
    assert.equal(await use.evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Space");
    assert.equal(await secret.evaluate(el => el === document.activeElement && el.type === "password"), true);
    assert.equal(await secret.inputValue(), "Ab2!".padEnd(24, "c"));
    await generator.click();
    await button("Close generator").click();
    assert.equal(await generator.evaluate(el => el === document.activeElement), true);
    await generator.click();
    await page.getByRole("combobox", { name: "Length" }).selectOption("64");
    await page.getByLabel("Digits", { exact: true }).uncheck();
    await page.getByLabel("Symbols").uncheck();
    await button("Generate").click();
    await button("Regenerate").waitFor();
    await mode.selectOption("passphrase");
    assert.equal(await use.isDisabled(), true);
    await page.getByRole("combobox", { name: "Words" }).selectOption("12");
    await button("Generate").click();
    await button("Regenerate").waitFor();
    assert.equal(await page.locator("#draft-content").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    await button("Discard").click();
    assert.equal(await secret.inputValue(), "Ab2!".padEnd(24, "c"));
    await generator.click();
    await button("Generate").click();
    await button("Regenerate").waitFor();
    await type.selectOption("card");
    assert.equal(await page.locator("#generator").evaluate(el => el.hidden), true);
    await page.setViewportSize({ width: 450, height: 540 });
    await assertClean();
    await type.selectOption("sample_login");
    await title.fill("Garden practice");
    await site.fill("https://garden.invalid");
    await submit.click();
    assert.equal(await site.evaluate(el => el === document.activeElement), true);
    await site.fill("garden-1");
    await user.fill("name@host");
    await submit.click();
    assert.equal(await user.evaluate(el => el === document.activeElement), true);
    await user.fill("practice.user");
    for (const invalid of ["   ", "é".repeat(65)]) {
      await secret.fill(invalid);
      await submit.click();
      assert.equal(await secret.evaluate(el => el === document.activeElement), true);
      assert.match(await page.getByRole("alert").textContent(), /128/);
    }
    await secret.fill(" fictional passphrase ");
    await secret.press("Enter");
    const show = button("Reveal login and password");
    await show.waitFor();
    await assertClean();
    assert.equal(await page.locator("#login-mask").isVisible(), true);
    assert.equal(await page.locator("#otp-card").isVisible(), false);
    assert.doesNotMatch(await page.locator("body").textContent(), /fictional passphrase|practice\.user|garden-1/);
    await show.click();
    await page.getByText("https://garden-1.example.invalid", { exact: true }).waitFor();
    assert.equal(await page.locator("#item-fields dd").last().textContent(), " fictional passphrase ");
    assert.equal(await page.getByRole("link").count(), 0);
    await edit.click();
    await secret.waitFor();
    assert.equal(await page.locator("#item-fields").textContent(), "");
    assert.equal(await secret.getAttribute("type"), "password");
    assert.equal(await secret.inputValue(), " fictional passphrase ");
    await generator.click();
    await mode.selectOption("passphrase");
    await button("Generate").click();
    await button("Regenerate").waitFor();
    assert.equal(await secret.inputValue(), " fictional passphrase ");
    await use.click();
    assert.equal(await secret.inputValue(), Array(10).fill("garden").join("-"));
    await secret.fill("updated sample");
    await generator.click();
    await button("Generate").click();
    await button("Regenerate").waitFor();
    await save.click();
    await show.waitFor();
    await assertClean();
    await show.click();
    await page.getByText("updated sample", { exact: true }).waitFor();
    await button("Hide login and password").click();
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await edit.click();
    await remove.click();
    await button("Remove item").click();
    await page.waitForFunction(() => document.activeElement.id === "search" && window.removed === 2);
    await assertClean();
    assert.equal(await page.locator("#items li").count(), 0);
    await add.click();
    await type.selectOption("sample_login");
    await site.fill("discard");
    await user.fill("discard");
    await secret.fill("discard");
    await generator.click();
    await button("Generate").click();
    await button("Regenerate").waitFor();
    await page.setViewportSize({ width: 320, height: 530 });
    await type.selectOption("sample_password");
    await assertClean();
    assert.equal(await site.isVisible(), false);
    assert.equal(await user.isVisible(), false);
    assert.equal(await page.locator("#draft-website").isDisabled(), true);
    assert.equal(await page.locator("#draft-username").isDisabled(), true);
    assert.equal(await page.locator("#generator").evaluate(el => el.hidden), true);
    await title.fill("Spare");
    await secret.fill("   ");
    await submit.click();
    assert.equal(await secret.evaluate(el => el === document.activeElement), true);
    await secret.fill(" first example ");
    await secret.press("Enter");
    const showPassword = button("Reveal password");
    await showPassword.waitFor();
    await assertClean();
    assert.equal(await page.locator("#login-mask").isVisible(), true);
    assert.equal(await page.locator("#otp-card").isVisible(), false);
    assert.doesNotMatch(await page.locator("body").textContent(), /first example/);
    await showPassword.press("Enter");
    await button("Hide password").waitFor();
    assert.deepEqual(await page.locator("#item-fields dd").allTextContents(), [" first example "]);
    await button("Hide password").press("Space");
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await edit.click();
    await secret.waitFor();
    assert.equal(await secret.inputValue(), " first example ");
    assert.equal(await secret.getAttribute("type"), "password");
    assert.equal(await duplicate.isVisible(), false);
    await generator.click();
    await button("Generate").click();
    await button("Regenerate").waitFor();
    assert.equal(await secret.inputValue(), " first example ");
    assert.equal(await page.locator("#draft-content").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    await use.press("Enter");
    assert.equal(await secret.inputValue(), "Ab2!".padEnd(24, "c"));
    await save.click();
    await showPassword.waitFor();
    await assertClean();
    await showPassword.click();
    await page.getByText("Ab2!".padEnd(24, "c"), { exact: true }).waitFor();
    await edit.click();
    await remove.click();
    await button("Remove item").click();
    await page.waitForFunction(() => window.removed === 3 && document.activeElement.id === "search");
    await assertClean();
    assert.equal(await page.locator("#items li").count(), 0);
    await page.setViewportSize({ width: 450, height: 540 });
    for (const kind of ["sample_password", "sample_login"]) {
      await add.click();
      await type.selectOption(kind);
      await secret.fill("discard on lock");
      await generator.click();
      await button("Generate").click();
      await button("Regenerate").waitFor();
      await page.keyboard.press("Escape");
      await open.waitFor();
      await assertClean();
      assert.equal(await page.locator("#generation-status").textContent(), "");
      await open.click();
    }
    await add.click();
    await type.selectOption("identity");
    await alias.fill("discard");
    await button("Cancel").click();
    await assertClean();
    await add.click();
    await type.selectOption("identity");
    await title.fill("Wait");
    await page.getByLabel("First name").fill("Test");
    await page.getByLabel("Last name").fill("Example");
    await alias.fill("invented");
    await submit.click();
    await page.waitForFunction(() => window.releaseRecord);
    await page.keyboard.press("Escape");
    await open.waitFor();
    await page.evaluate(() => window.releaseRecord());
    await assertClean();
    assert.equal(await page.evaluate(() => Object.values(window.waitingRecord.record).every(v => !v)), true);
    await open.click();
    await add.click();
    await title.fill("Delayed");
    await note.fill("Pending content");
    await submit.click();
    await page.waitForFunction(() => window.finish);
    await page.keyboard.press("Escape");
    await open.waitFor();
    await page.evaluate(() => window.finish());
    assert.deepEqual(await page.evaluate(() => [window.pending.title, window.pending.note]), ["", ""]);
    await draftGone();
    assert.equal(await add.isVisible(), false);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});

test("opt-in sample preview imports only selected items, once per source and ordinal", { skip: !playwright }, async () => {
  const browser = await require(playwright).chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 800, height: 600 } });
    const page = await context.newPage();
    page.setDefaultTimeout(4000);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) {
        errors.push(url.pathname);
        return route.abort();
      }
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    await page.addInitScript(() => {
      window.__DEEPHATCH_SAMPLE_NOTES__ = true;
      window.__DEEPHATCH_IMPORT__ = true;
      window.__DEEPHATCH_OTP__ = true;
      window.additions = [];
      let rows = [];
      window.seedMatches = () => {
        rows = ["card", "sample_login"].map((kind, i) => ({
          id: "session-note-" + String(i).repeat(32), title: "1Password sample " + kind, kind: "secure_note",
        }));
      };
      const collision = (one, ordinal) => one && rows.some(row =>
        row.kind === "secure_note" && row.title === "1Password sample " + ({ 5: "card", 7: "sample_login" })[ordinal]) &&
        !window.additions.includes("one_password:" + ordinal);
      let expected;
      window.__TAURI__ = {
        event: { listen: async () => {} },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") return { session: "synthetic" };
          if (command === "demo_lock") { rows = []; window.additions = []; return; }
          if (command === "demo_search") return rows.filter(row => row.title.includes(fields.query));
          if (fields.source === "archive") {
            const title = "Fictional travel plan";
            const collision = rows.some(row => row.title === title);
            if (command === "demo_import_preview") {
              const preview = "c".repeat(32);
              expected = { session: "synthetic", source: fields.source, preview };
              return { preview, rows: [1, 2, 3, 4, 5].map(ordinal => {
                const imported = window.additions.includes("archive:" + ordinal);
                if (ordinal > 3) return { ordinal, imported, collision: false, kind: "login",
                  mapping: ordinal === 4 ? "login" : "review", omissions: ordinal === 4 ? [] : ["history"] };
                return { ordinal, imported, collision: collision && ordinal !== 3 && !imported,
                  kind: "secure_note", mapping: ordinal === 3 ? "review" : "secure_note", omissions: ordinal === 3 ? ["inactive"] : [] };
              }) };
            }
            if (command === "demo_import_note") {
              const [ordinal] = fields.ordinals;
              if (!expected || fields.preview !== expected.preview || fields.ordinals.length > 1 ||
                  (ordinal && JSON.stringify(fields.keepBoth) !== JSON.stringify(collision && ordinal < 3 ? [ordinal] : []))) throw new Error("wrong decision");
              expected = null;
              if (!ordinal) return [];
              const id = (ordinal === 4 ? "session-record-" : "session-note-") + "c".repeat(31) + ordinal;
              window.additions.push("archive:" + ordinal);
              rows.push(ordinal === 4 ? { title: "Lodge fixture", id, kind: "sample_login" } : { title, id, kind: "secure_note" });
              return [id];
            }
          }
          const one = fields.source === "one_password";
          if (command === "demo_import_guide") {
            if (Object.keys(fields).length !== 1 || fields.session !== "synthetic") throw new Error("bad scope");
            return {
              categories: [...Array.from({ length: 22 }, (_, i) => "Category " + (i + 1)), "Custom category", "Unknown category"]
                .map(label => ({ label, display: "Sample", creation: "Planned", preservation: "Manual review",
                  examples: label === "Unknown category" ? [] : [
                    { label: "Website", value: "gallery.example.invalid" },
                    { label: "Account", value: "Fictional example user" },
                    { label: "Password", value: "Not included" },
                  ],
                  backend: "Check destination support", action: "Review " + label })),
              checks: ["One-time passwords", "Passkeys", "Attachments", "Recovery codes", "SSH keys", "Password history"]
                .map(label => ({ label, action: "Check this before removing the original." })),
            };
          }
          if (command === "demo_import_preview") {
            const imported = window.additions.filter(key => key.startsWith(fields.source + ":")).length === 4;
            const preview = imported ? "" : (one ? "a" : "b").repeat(32);
            expected = { session: "synthetic", source: fields.source, preview };
            const note = { kind: "secure_note", mapping: "secure_note", omissions: [] };
            const login = { kind: "login", mapping: "review", omissions: one ?
              ["credentials", "history", "hotp", "passkey"] : ["credentials", "totp", "passkey"] };
            const unsupported = { kind: one ? "card" : "identity", mapping: "unsupported",
              omissions: one ? ["inactive", "unsupported_type"] : ["unsupported_type"] };
            const review = { kind: "secure_note", mapping: "review", omissions: [one ? "files" : "custom_fields"] };
            const decisions = one ? [note, login, unsupported, review] : [login, note, review, unsupported];
            for (const kind of ["card", "identity", "login"]) decisions.push({ kind, mapping: kind, omissions: [] });
            return { preview, rows: decisions.map((row, i) => ({
              ordinal: i + 1, ...row, collision: collision(one, i + 1), imported: window.additions.includes(fields.source + ":" + (i + 1)),
            })) };
          }
          if (command === "demo_reveal") {
            const row = rows.find(row => row.id === fields.id);
            if (row.title === "Fictional travel plan") return { ...row, note: row.id.endsWith("2") ? "South route" : "North route", fields: [] };
            if (row.kind === "secure_note") return { ...row, note: "Original fictional note", fields: [] };
            if (row.kind === "sample_login") return { ...row, note: "", fields: [
              { label: "Website", value: "https://mock.example.invalid" },
              { label: "Username", value: "Private alias" },
              { label: "Password", value: "Private sample_login" },
            ] };
            return { ...row, note: "", fields: [{ label: "Name", value: "Private " + row.kind }] };
          }
          if (command === "demo_import_note") {
            const { ordinals } = fields;
            const keepBoth = ordinals.filter(ordinal => collision(one, ordinal));
            if (!expected.preview || JSON.stringify({ ...expected, ordinals, keepBoth }) !== JSON.stringify(fields) ||
                !Array.isArray(ordinals) || !ordinals.length || new Set(ordinals).size !== ordinals.length) {
              throw new Error("wrong preview");
            }
            const pending = ordinals.map(ordinal => {
              const key = fields.source + ":" + ordinal;
              const kind = { [one ? 1 : 2]: "secure_note", 5: "card", 6: "identity", 7: "sample_login" }[ordinal];
              if (!kind || window.additions.includes(key)) throw new Error("ineligible");
              const note = kind === "secure_note";
              const title = (one ? "1Password" : "Bitwarden") + " sample " + (note ? "note" : kind);
              const id = (note ? "session-note-" : "session-record-") + expected.preview.slice(1) + ordinal;
              return { key, item: { id, title, kind } };
            });
            for (const { key, item } of pending) {
              window.additions.push(key);
              rows.push(item);
            }
            expected = null;
            return pending.map(({ item }) => item.id);
          }
        } },
      };
    });
    await page.goto("https://native-demo.test/");
    const button = name => page.getByRole("button", { name, exact: true });
    const open = button("Unlock sample vault");
    const preview = button("Import sample");
    const review = button("Review import");
    const receipt = page.getByRole("dialog", { name: "Last import" });
    async function checkReceipt(name, outcomes) {
      const count = outcomes.filter(label => label === "Added now").length;
      assert.equal(await page.locator("#receipt-summary").textContent(), count + " added from " + name);
      await review.press("Enter");
      await receipt.waitFor();
      assert.equal(await receipt.getByRole("listitem").count(), 7);
      assert.deepEqual(await receipt.locator(".receipt-outcome").allTextContents(), outcomes);
      const earlier = outcomes.filter(label => label === "Added earlier this session").length;
      assert.equal(await receipt.locator("#receipt-counts").textContent(),
        name + " · " + count + " added now · " + earlier + " earlier · " + (4 - count - earlier) + " not selected · 3 blocked");
      assert.equal(await receipt.locator("#receipt-reading").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await receipt.getByRole("checkbox").count(), 0);
      assert.deepEqual(await receipt.getByRole("button").allTextContents(), ["Close", "Lock now"]);
      assert.doesNotMatch(await receipt.textContent(), /Private|mock.example|session-|a{32}|b{32}|sample note|sample card/);
      assert.match(await receipt.textContent(), name === "1Password" ? /credentials, history.*HOTP.*passkeys.*files/ : /credentials.*TOTP.*passkeys.*custom fields/);
      assert.match(await receipt.textContent(), /unsupported type/i);
      assert.equal(await receipt.evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await receipt.locator(":focus").getAttribute("id"), "receipt-reading");
      await page.keyboard.press("End");
      await page.keyboard.press("Tab");
      assert.equal(await button("Close").evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Enter");
      assert.equal(await review.evaluate(el => el === document.activeElement), true);
      assert.equal(await page.locator("#receipt-rows").textContent(), "");
    }
    const confirm = button("Add selected");
    const source = page.getByRole("combobox", { name: "Sample source" });
    const status = page.locator("#import-status");
    const dialog = page.getByRole("dialog", { name: "Import a sample" });
    await open.click();
    for (const [width, key, name] of [[860, "one_password", "1Password"], [320, "bitwarden", "Bitwarden"]]) {
      await page.setViewportSize({ width, height: width === 320 ? 530 : 580 });
      await button("New Item").click();
      const composer = page.locator("#composer");
      for (const kind of ["card", "identity", "sample_login", "sample_password", "secure_note"]) {
        await page.getByLabel("Item type", { exact: true }).selectOption(kind);
        assert.equal(await composer.locator("#draft-content").evaluate(el => el.scrollWidth <= el.clientWidth), true);
        const last = composer.locator("[data-kind]:visible :is(input,textarea):visible").last();
        await last.focus();
        assert.equal(await last.evaluate(input => {
          const field = input.getBoundingClientRect();
          const footer = document.querySelector("#composer .compose-actions").getBoundingClientRect();
          return field.bottom <= footer.top && footer.bottom <= innerHeight;
        }), true);
        assert.equal(await composer.locator("[data-kind]:visible").getAttribute("data-kind"), kind);
      }
      await button("Cancel").click();
      await page.locator("#type-filter").selectOption("sample_passport");
      await preview.focus();
      await page.keyboard.press("Enter");
      await source.waitFor();
      assert.equal(await source.evaluate(el => el === document.activeElement), true);
      await source.selectOption(key);
      await page.getByText("7 items · 4 eligible · 0 added · 3 omitted").waitFor();
      assert.equal(await dialog.getByRole("listitem").count(), 7);
      const choices = dialog.getByRole("checkbox");
      assert.equal(await choices.count(), 4);
      const warning = "This import cannot transfer one-time password (OTP) setup or passkeys. If you use either, check access separately.";
      const loginChoice = dialog.getByRole("checkbox", { name: "7. Login" });
      assert.equal(await dialog.getByText(warning, { exact: true }).count(), 1);
      assert.equal(await loginChoice.getAttribute("aria-describedby"), "login-warning-7");
      const reviewLogin = dialog.getByRole("listitem").filter({ hasText: /Login.*Review separately/ });
      assert.equal(await reviewLogin.getByRole("checkbox").count(), 0);
      const one = key === "one_password";
      const guidance = reviewLogin.locator(".login-warning");
      assert.equal(await guidance.getAttribute("id"), one ? "login-warning-2" : "login-warning-1");
      assert.match(await reviewLogin.textContent(), one ? /credentials, history/ : /credentials/);
      assert.match(await guidance.textContent(), one ? /Counter-based codes .HOTP./ : /Time-based codes .TOTP./);
      assert.match(await guidance.textContent(), /and passkeys won’t transfer/);
      assert.match(await guidance.textContent(), one ? /instructions.*advance the counter/ : /set up and verify/);
      assert.match(await guidance.textContent(), /new passkey.*test/i);
      assert.doesNotMatch(await dialog.locator("#import-rows").textContent(), one ? /TOTP/ : /HOTP/);
      await page.setViewportSize({ width: 320, height: 530 });
      assert.equal(await guidance.evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await dialog.locator("#preview-panel").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      await page.setViewportSize({ width, height: width === 320 ? 530 : 580 });
      assert.equal(await reviewLogin.locator("a, button, input").count(), 0);
      assert.doesNotMatch(await dialog.textContent(), /Private|mock.example.invalid/);
      assert.equal(await dialog.getByRole("checkbox", { checked: true }).count(), 0);
      assert.equal(await confirm.isDisabled(), true);
      const unsupported = dialog.locator("li span").filter({ hasText: "Unsupported record" });
      assert.equal(await unsupported.textContent(), key === "one_password" ?
        "Unsupported record · inactive item" : "Unsupported record");
      assert.match(await dialog.textContent(), key === "bitwarden" ? /custom fields/ : /files/);
      assert.doesNotMatch(await dialog.textContent(), /sample note|a{32}|b{32}/);
      assert.equal(await dialog.locator("#preview-panel").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await confirm.evaluate(el => el.getBoundingClientRect().bottom <= innerHeight), true);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
      assert.equal(await page.evaluate(k => window.additions.some(item => item.startsWith(k + ':')), key), false);
      await page.keyboard.press("Tab");
      const guide = button("Migration guide");
      assert.equal(await guide.evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Enter");
      const panel = page.getByRole("dialog", { name: "Migration guide" });
      const picker = panel.getByRole("combobox", { name: "1Password category" });
      await picker.waitFor();
      assert.equal(await picker.evaluate(el => el === document.activeElement), true);
      assert.equal(await picker.locator("option").count(), 24);
      assert.equal(await panel.getByRole("heading", { level: 4 }).count(), 6);
      assert.equal(await panel.getByRole("link").count(), 0);
      assert.equal(await panel.locator("#guide-panel").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await confirm.isVisible(), false);
      const example = page.locator("#example-fields");
      const revealExample = button("Reveal example");
      assert.deepEqual(await example.locator("dt").allTextContents(), ["Website", "Account", "Password"]);
      assert.deepEqual(await example.locator("dd").allTextContents(), ["Hidden", "Hidden", "Hidden"]);
      assert.doesNotMatch(await page.locator("body").textContent(), /gallery.example.invalid|Fictional example user/);
      await page.keyboard.press("Tab");
      assert.equal(await revealExample.evaluate(el => el === document.activeElement), true);
      assert.equal(await revealExample.getAttribute("aria-expanded"), "false");
      await page.keyboard.press("Enter");
      assert.equal(await button("Hide example").getAttribute("aria-expanded"), "true");
      assert.deepEqual(await example.locator("dd").allTextContents(),
        ["gallery.example.invalid", "Fictional example user", "Not included"]);
      assert.equal(await panel.locator("#guide-panel").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await example.locator("a, input").count(), 0);
      await page.keyboard.press("Space");
      assert.equal(await revealExample.evaluate(el => el === document.activeElement), true);
      assert.doesNotMatch(await example.textContent(), /gallery.example.invalid|Fictional example user/);
      await page.keyboard.press("Enter");
      await page.keyboard.press("Shift+Tab");
      assert.equal(await picker.evaluate(el => el === document.activeElement), true);
      await picker.selectOption("Category 2");
      assert.deepEqual(await example.locator("dd").allTextContents(), ["Hidden", "Hidden", "Hidden"]);
      await page.keyboard.press("u");
      assert.equal(await picker.inputValue(), "Unknown category");
      assert.equal(await example.textContent(), "");
      assert.equal(await revealExample.isVisible(), false);
      assert.match(await panel.locator("#guide-detail").textContent(), /Review Unknown category/);
      await picker.selectOption("Custom category");
      assert.match(await panel.locator("#guide-detail").textContent(), /Review Custom category/);
      await page.keyboard.press("Tab");
      await page.keyboard.press("Enter");
      assert.match(await example.textContent(), /gallery.example.invalid/);
      await page.keyboard.press("Tab");
      assert.equal(await panel.getByRole("region", {name:"Category details and migration checks"}).evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("End");
      await page.waitForFunction(() => {
        const target = document.querySelector("#guide-checks p:last-child");
        return target.getBoundingClientRect().bottom <= document.querySelector("#guide-actions").getBoundingClientRect().top;
      });
      await page.keyboard.press("Tab");
      assert.equal(await button("Back to preview").evaluate(el => el === document.activeElement && el.getBoundingClientRect().bottom <= innerHeight), true);
      await page.keyboard.press("Enter");
      assert.equal(await guide.evaluate(el => el === document.activeElement), true);
      assert.equal(await source.inputValue(), key);
      assert.equal(await page.locator("#guide-category option").count(), 0);
      assert.equal(await example.textContent(), "");
      const count = page.locator("#import-count");
      assert.equal(await count.textContent(), "0 selected");
      await page.keyboard.press("Tab");
      assert.equal(await button("Select all eligible").evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Enter");
      assert.equal(await dialog.getByRole("checkbox", { checked: true }).count(), 4);
      assert.equal(await confirm.getAttribute("aria-describedby"), "import-count login-warning-7");
      assert.equal(await count.textContent(), "4 selected");
      assert.equal(await page.locator("#import-limit").isVisible(), true);
      assert.equal(await confirm.evaluate(el => el.getBoundingClientRect().bottom <= innerHeight), true);
      assert.equal(await count.evaluate(el => el.getBoundingClientRect().bottom <= innerHeight), true);
      assert.equal(await button("Clear selection").evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Space");
      assert.equal(await confirm.isDisabled(), true);
      await page.keyboard.press("Tab");
      assert.equal(await choices.first().evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Space");
      assert.equal(await choices.first().isChecked(), true);
      assert.equal(await count.textContent(), "1 selected");
      assert.equal(await page.locator("#import-limit").isVisible(), false);
      assert.equal(await confirm.getAttribute("aria-describedby"), "import-count");
      for (let step = 0; step < 5; step++) await page.keyboard.press("Tab");
      assert.equal(await confirm.evaluate(el => el === document.activeElement), true);
      await page.keyboard.press("Enter");
      await page.getByRole("heading", { name: name + " sample note" }).waitFor();
      assert.equal(await page.locator("#type-filter").inputValue(), "");
      const selected = page.locator('#items button[data-item][aria-pressed="true"]');
      assert.equal(await selected.evaluate(el => el === document.activeElement), true);
      assert.equal(await page.locator("#note-body").isHidden(), true);
      const first = one ? ["Added now", "Blocked"] : ["Blocked", "Added now"];
      await checkReceipt(name, [...first, "Blocked", "Blocked", "Not selected", "Not selected", "Not selected"]);
      for (const [kind, left] of [["identity", 3], ["card", 2], ["sample_login", 1]]) {
        await preview.click();
        await source.selectOption(key);
        const summary = page.getByText("7 items · " + left + " eligible · " + (4 - left) + " added · 3 omitted");
        await summary.waitFor();
        assert.equal(await choices.count(), left);
        assert.equal(await confirm.isDisabled(), true);
        assert.doesNotMatch(await page.locator("body").textContent(), /Private/);
        const card = dialog.getByRole("checkbox", { name: "5. Card" });
        const login = kind === "sample_login";
        if (login) {
          await loginChoice.focus();
          await page.keyboard.press("Space");
        } else await card.check();
        if (kind === "identity") {
          await source.selectOption(key === "one_password" ? "bitwarden" : "one_password");
          await source.selectOption(key);
          await summary.waitFor();
          assert.equal(await card.isChecked(), false);
          assert.equal(await confirm.isDisabled(), true);
          assert.equal(await count.textContent(), "0 selected");
          await card.focus();
          await page.keyboard.press("Tab");
          await page.keyboard.press("Space");
          assert.equal(await dialog.getByRole("checkbox", { name: "6. Identity" }).isChecked(), true);
        }
        await confirm.click();
        await page.getByRole("heading", { name: name + " sample " + kind }).waitFor();
        assert.equal(await selected.evaluate(el => el === document.activeElement), true);
        assert.equal(await page.locator("#item-fields").textContent(), "");
        if (login) {
          assert.equal(await page.locator("#login-mask").isVisible(), true);
          assert.equal(await page.locator("#otp-card").isHidden(), true);
          assert.equal(await button("Edit item").isVisible(), true);
        }
        await button(login ? "Reveal login and password" : "Reveal " + kind + " details").click();
        await page.getByText("Private " + kind).waitFor();
        if (login) {
          const earlier = "Added earlier this session";
          await checkReceipt(name, [...(one ? [earlier, "Blocked"] : ["Blocked", earlier]),
            "Blocked", "Blocked", earlier, earlier, "Added now"]);
          assert.equal(await page.locator("#item-fields").textContent(), "");
        }
      }
      await preview.click();
      await source.selectOption(key);
      await page.getByText(/All 4 eligible items added/).waitFor();
      assert.equal(await choices.count(), 0);
      assert.equal(await dialog.getByText("Already added", { exact: true }).count(), 4);
      assert.equal(await dialog.getByText(warning, { exact: true }).count(), 1);
      assert.doesNotMatch(await page.locator("body").textContent(), /Private|mock.example.invalid/);
      assert.equal(await confirm.isDisabled(), true);
      await button("Close").click();
    }
    assert.deepEqual(await page.evaluate(() => window.additions), [
      "one_password:1", "one_password:6", "one_password:5", "one_password:7",
      "bitwarden:2", "bitwarden:6", "bitwarden:5", "bitwarden:7",
    ]);
    await preview.click();
    await status.waitFor();
    await button("Migration guide").click();
    await page.locator("#guide-category").waitFor();
    await button("Reveal example").click();
    assert.match(await page.locator("#example-fields").textContent(), /gallery.example.invalid/);
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.equal(await page.locator("#guide-category option").count(), 0);
    assert.equal(await page.locator("#guide-checks").textContent(), "");
    assert.equal(await page.locator("#example-fields").textContent(), "");
    assert.equal(await page.locator("#guide-detail").textContent(), "");
    assert.equal(await page.locator("#import-rows li").count(), 0);
    assert.equal(await status.textContent(), "");
    assert.doesNotMatch(await page.locator("body").textContent(), /sample note|Already added/);
    await open.click();
    await preview.click();
    await button("Select all eligible").click();
    await dialog.getByRole("checkbox", { name: "5. Card" }).uncheck();
    assert.equal(await page.locator("#import-count").textContent(), "3 selected");
    await button("Close").click();
    await preview.click();
    await button("Select all eligible").waitFor();
    assert.equal(await page.locator("#import-count").textContent(), "0 selected");
    await button("Select all eligible").click();
    await confirm.click();
    await page.getByRole("heading", { name: "1Password sample note" }).waitFor();
    assert.deepEqual(await page.evaluate(() => window.additions),
      ["one_password:1", "one_password:5", "one_password:6", "one_password:7"]);
    assert.equal(await page.locator("#items li").count(), 4);
    await checkReceipt("1Password", ["Added now", "Blocked", "Blocked", "Blocked", "Added now", "Added now", "Added now"]);
    assert.equal(await page.locator("#note-body").isHidden(), true);
    await preview.click();
    await source.selectOption("bitwarden");
    await button("Select all eligible").click();
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.equal(await page.locator("#import-count").textContent(), "");
    assert.equal(await page.locator("#receipt-summary").textContent(), "");
    assert.equal(await review.isVisible(), false);
    assert.equal(await page.locator("#import-rows li").count(), 0);
    assert.doesNotMatch(await page.locator("#import-dialog").textContent(), /HOTP|TOTP|new passkey/);
    assert.equal(await page.locator("#import-confirm").isDisabled(), true);

    await page.evaluate(() => window.seedMatches());
    await open.click();
    await preview.click();
    const bulk = button("Select non-matches");
    const keep = dialog.getByRole("checkbox", { name: "Keep both for 5. Card" });
    const loginKeep = dialog.getByRole("checkbox", { name: "Keep both for 7. Login" });
    const card = dialog.getByRole("checkbox", { name: "5. Card", exact: true });
    await bulk.waitFor();
    assert.equal(await card.isDisabled(), true);
    assert.equal(await keep.getAttribute("aria-describedby"), "match-warning-5");
    assert.equal(await loginKeep.getAttribute("aria-describedby"), "match-warning-7 login-warning-7");
    assert.equal(await dialog.locator("#preview-panel").evaluate(el => el.scrollWidth <= el.clientWidth), true);
    assert.doesNotMatch(await dialog.textContent(), /sample card|sample_login|Original fictional note/);
    await bulk.click();
    assert.equal(await page.locator("#import-count").textContent(), "2 selected");
    assert.equal(await keep.isChecked(), false);
    assert.equal(await loginKeep.isChecked(), false);
    await button("Clear non-matches").click();
    await keep.focus();
    await page.keyboard.press("Space");
    assert.equal(await card.isEnabled(), true);
    assert.equal(await confirm.isDisabled(), true);
    await page.keyboard.press("Tab");
    assert.equal(await card.evaluate(el => el === document.activeElement), true);
    await page.keyboard.press("Space");
    assert.equal(await confirm.getAttribute("aria-describedby"), "import-count match-warning-5");
    assert.equal(await page.locator("#import-limit").isHidden(), true);
    await keep.uncheck();
    assert.equal(await card.isChecked(), false);
    assert.equal(await confirm.isDisabled(), true);
    await keep.check();
    await bulk.click();
    assert.equal(await card.isChecked(), false);
    await source.selectOption("bitwarden");
    await source.selectOption("one_password");
    await bulk.waitFor();
    assert.equal(await keep.isChecked(), false);
    assert.equal(await card.isDisabled(), true);
    await keep.check();
    await card.check();
    await confirm.click();
    await page.getByRole("heading", { name: "1Password sample card" }).waitFor();
    assert.deepEqual(await page.evaluate(() => window.additions), ["one_password:5"]);
    assert.equal(await page.locator("#items li").filter({ hasText: "1Password sample card" }).count(), 2);
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await button("Reveal card details").click();
    await page.getByText("Private card").waitFor();
    await page.locator('#items button[data-item="session-note-' + "0".repeat(32) + '"]').click();
    await button("Reveal note").click();
    await page.getByText("Original fictional note").waitFor();
    await preview.click();
    await loginKeep.check();
    await dialog.getByRole("checkbox", { name: "7. Login", exact: true }).check();
    assert.equal(await page.locator("#import-limit").isVisible(), true);
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.equal(await page.locator("#import-rows input").count(), 0);
    assert.equal(await page.locator("#import-confirm").getAttribute("aria-describedby"), null);
    assert.doesNotMatch(await page.locator("body").textContent(), /Keep both|Original fictional note/);
    await open.click();
    await preview.click();
    await button("Select all eligible").click();
    await confirm.click();
    await review.click();
    await receipt.waitFor();
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.equal(await page.locator("#receipt-rows").textContent(), "");
    assert.equal(await page.locator("#receipt-counts").textContent(), "");
    assert.equal(await page.locator("#receipt-summary").textContent(), "");
    assert.equal(await review.isVisible(), false);
    await page.setViewportSize({ width: 320, height: 530 });
    await open.press("Enter");
    const openArchive = async () => {
      await preview.press("Enter");
      await source.pressSequentially("1pux");
      assert.equal(await source.inputValue(), "archive");
      await dialog.getByText(/Review separately · inactive item/).waitFor();
      assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth), true);
      assert.equal(await confirm.isDisabled(), true);
      assert.equal(await page.locator("#import-all").isVisible(), false);
      assert.doesNotMatch(await dialog.textContent(), /Fictional travel plan|South route|North route/);
    };
    await openArchive();
    const radios = dialog.getByRole("radio", { name: /[12]\. Secure [Nn]ote/ });
    assert.equal(await radios.count(), 2);
    await radios.first().press("ArrowDown");
    assert.equal(await radios.last().isChecked(), true);
    await page.locator("#import-close").press("Enter");
    assert.deepEqual(await page.evaluate(() => window.additions), []);
    await openArchive();
    await radios.first().press("ArrowDown");
    await confirm.press("Enter");
    await page.locator("#detail-title").filter({ hasText: "Fictional travel plan" }).waitFor();
    const south = await page.locator("#item-id").textContent();
    assert.equal(await page.locator("#note-body").textContent(), "");
    await page.locator("#reveal").press("Enter");
    await page.getByText("South route", { exact: true }).waitFor();
    await openArchive();
    assert.equal(await radios.count(), 1);
    assert.equal(await radios.first().isDisabled(), true);
    await dialog.getByRole("checkbox", { name: /Keep both/ }).press("Space");
    await radios.first().press("Space");
    await confirm.press("Enter");
    await page.locator("#detail-title").filter({ hasText: "Fictional travel plan" }).waitFor();
    assert.notEqual(await page.locator("#item-id").textContent(), south);
    assert.equal(await page.locator("#note-body").textContent(), "");
    await page.locator("#reveal").press("Enter");
    await page.getByText("North route", { exact: true }).waitFor();
    await openArchive();
    assert.match(await dialog.textContent(), /Review separately · history/);
    assert.equal(await dialog.getByRole("radio").count(), 1);
    await dialog.getByRole("radio", { name: "4. Login" }).press("Space");
    assert.equal(await page.locator("#import-limit").isVisible(), true);
    await confirm.press("Enter");
    await page.locator("#detail-title").filter({ hasText: "Lodge fixture" }).waitFor();
    assert.equal(await page.locator("#login-mask").isVisible(), true);
    assert.equal(await page.locator("#item-fields").textContent(), "");
    await page.locator("#reveal").press("Enter");
    await page.getByText("Private alias", { exact: true }).waitFor();
    assert.equal(await page.locator("#item-fields a").count(), 0);
    await review.press("Enter");
    await receipt.waitFor();
    assert.equal(await receipt.getByRole("listitem").count(), 5);
    assert.deepEqual(await receipt.locator(".receipt-outcome").allTextContents(),
      ["Added earlier this session", "Added earlier this session", "Blocked", "Added now", "Blocked"]);
    assert.doesNotMatch(await page.locator("body").textContent(), /Private alias|Private sample_login/);
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /Fictional travel plan|South route|North route|Lodge fixture|Private alias/);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});

test("sample code is keyboard accessible, isolated from the password and removed on expiry",
  { skip: !playwright }, async () => {
    const browser = await require(playwright).chromium.launch();
    try {
      const page = await browser.newPage({ offline: true, viewport: { width: 450, height: 700 } });
      page.setDefaultTimeout(4000);
      const errors = [];
      page.on("pageerror", () => errors.push("page error"));
      page.on("console", event => { if (event.text().includes("004201")) errors.push("logged code"); });
      await page.route("**/*", route => {
        const url = new URL(route.request().url());
        const asset = files[url.pathname];
        if (url.origin !== "https://native-demo.test" || !asset) {
          errors.push("unexpected request");
          return route.abort();
        }
        return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
      });
      await page.clock.install({ time: new Date(0) });
      await page.clock.pauseAt(new Date(28000));
      await page.addInitScript(() => {
        window.__DEEPHATCH_SAMPLE_NOTES__ = true;
        window.__DEEPHATCH_IMPORT__ = true;
        window.__DEEPHATCH_OTP__ = true;
        window.calls = 0;
        const login = { id: "synthetic-login", title: "Sample login", kind: "sample_login" };
        window.__TAURI__ = {
          event: { listen: async () => {} },
          core: { async invoke(command) {
            if (command === "demo_unlock") return { session: "test" };
            if (command === "demo_search") return [login];
            if (command === "demo_reveal") return {
              ...login, note: "", fields: ["Website", "Username", "Password"].map(label =>
                ({ label, value: "private-" + label })),
            };
            if (command === "demo_totp") {
              window.calls++;
              return { code: "004201", expires_at_ms: (Math.floor(Date.now() / 30000) + 1) * 30000 };
            }
          } },
        };
      });
      await page.goto("https://native-demo.test/");
      const press = key => page.keyboard.press(key);
      const focused = page.locator(":focus");
      const code = page.locator("#otp-code");
      const hidden = async () => {
        assert.equal(await code.textContent(), "");
        assert.equal(await page.locator("#otp-countdown").textContent(), "");
        assert.doesNotMatch(await page.locator("body").ariaSnapshot(), /004201/);
      };
      await page.locator("#unlock").press("Enter");
      await page.getByText("Sample login", { exact: true }).waitFor();
      await press("ArrowDown");
      await press("Enter");
      await page.getByRole("button", { name: "Reveal code" }).waitFor();
      await hidden();
      assert.equal(await page.evaluate(() => window.calls), 0);
      await press("Tab");
      await press("Enter");
      await page.getByText("private-Password").waitFor();
      await press("Tab");
      assert.equal(await focused.innerText(), "Reveal code");
      await press("Space");
      await code.waitFor();
      assert.equal(await code.textContent(), "004201");
      assert.equal(await focused.innerText(), "Hide code");
      assert.equal(await focused.getAttribute("aria-expanded"), "true");
      assert.equal(await page.locator("#item-fields").textContent(), "");
      assert.equal(await page.locator("#otp-countdown").textContent(), "Expires in 2 seconds");
      assert.equal(await code.evaluate(node => !!node.closest('[role="status"], [aria-live]')), false);
      await page.clock.runFor(1000);
      assert.equal(await page.locator("#otp-countdown").textContent(), "Expires in 1 second");
      await page.clock.runFor(1000);
      await hidden();
      assert.equal(await focused.innerText(), "Reveal code");
      assert.equal(await page.evaluate(() => window.calls), 1);
      await press("Enter");
      await code.waitFor();
      await press("Enter");
      await hidden();
      await press("Enter");
      await code.waitFor();
      await press("Shift+Tab");
      await press("Enter");
      await page.getByText("private-Password").waitFor();
      await hidden();
      await press("Tab");
      await press("Enter");
      await code.waitFor();
      await press("Escape");
      await hidden();
      assert.equal(await focused.getAttribute("id"), "unlock");
      assert.deepEqual(errors, []);
    } finally {
      await browser.close();
    }
  });

test("structured sample editors create, mask, update, remove and clear at 320px", { skip: !playwright }, async () => {
  const browser = await require(playwright).chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 320, height: 540 } });
    const page = await context.newPage();
    page.setDefaultTimeout(3500);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) {
        errors.push(url.pathname);
        return route.abort();
      }
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    const types = [
      "document|Document|Format|Description",
      "api_credential|API Credential|Service|Scope|Token*",
      "bank_account|Bank Account|Institution|Account number*|Routing number*",
      "crypto_wallet|Crypto Wallet|Wallet|Network",
      "database|Database|Host|Username|Password*",
      "driver_license|Driver License|Holder|Region|License number*",
      "email_account|Email Account|Address|Incoming server|Outgoing server",
      "medical_record|Medical Record|Provider|Record type",
      "membership|Membership|Organization|Level|Member ID*",
      "outdoor_license|Outdoor License|Permit type|Region|Permit number*",
      "passport|Passport|Holder|Issuing country|Passport number*",
      "reward_program|Reward Program|Program|Tier|Member ID*",
      "ssh_key|SSH Key|Purpose|Host",
      "server|Server|Host|Username|Password*",
      "social_security_number|Social Security Number|Name|Issuing agency|Identifier*",
      "software_license|Software License|Product|Edition|License key*",
      "wireless_router|Wireless Router|Network|Network password*|Admin password*",
    ].map(line => {
      const [slug, name, ...labels] = line.split("|");
      return { kind: "sample_" + slug, name, labels };
    });
    await page.addInitScript(types => {
      window.__DEEPHATCH_SAMPLE_NOTES__ = true;
      let saved, record, revision;
      window.__TAURI__ = {
        event: { listen: async () => {} },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") return { session: "sample" };
          if (command === "demo_lock") saved = record = undefined;
          if (command === "demo_search") return saved ? [saved] : [];
          if (command === "demo_begin_edit") {
            revision = "c".repeat(32);
            return { revision, title: saved.title, kind: saved.kind, record: structuredClone(record) };
          }
          if (["demo_update_item", "demo_delete_item"].includes(command)) {
            if (!revision || fields.revision !== revision || fields.id !== saved.id) throw new Error("stale");
            revision = null;
            if (command === "demo_delete_item") {
              if (fields.confirm !== true) throw new Error("unconfirmed");
              saved = record = undefined;
              return null;
            }
          }
          if (["demo_create_record", "demo_update_item"].includes(command)) {
            record = structuredClone(fields.record);
            if (Object.keys(record).length !== 2) throw new Error("extra fields");
            saved = { title: fields.title, kind: record.kind, id: "session-record-" + "a".repeat(32) };
            window.sentValues = fields.record.values;
            return saved.id;
          }
          if (command === "demo_reveal") {
            const { labels } = types.find(t => t.kind === saved.kind);
            return { ...saved, note: "", fields: labels.map((label, index) =>
              ({ label: label.replace("*", ""), value: record.values[index] })) };
          }
        } },
      };
    }, types);
    await page.goto("https://native-demo.test/");
    const button = name => page.getByRole("button", { name, exact: true });
    const open = button("Unlock sample vault");
    const add = button("New Item");
    const type = page.getByLabel("Item type", { exact: true });
    const inputs = page.locator("#structured-draft input");
    const mask = page.locator("#login-mask");
    await open.click();
    await add.click();
    await type.selectOption("sample_bank_account");
    await inputs.last().fill("discard me");
    await page.evaluate(() => { window.detached = [...document.querySelectorAll("#structured-draft input")]; });
    await type.selectOption("sample_password");
    assert.equal(await page.evaluate(() => window.detached.every(input => !input.value && !input.isConnected)), true);
    await type.selectOption("sample_bank_account");
    assert.equal(await inputs.last().inputValue(), "");
    await inputs.last().fill("discard me");
    await button("Cancel").click();
    assert.equal(await inputs.count(), 0);
    for (const { kind, name, labels } of types) {
      await add.press("Enter");
      await page.locator("#draft-title").fill("Practice");
      await type.selectOption({ label: name });
      assert.equal(await type.inputValue(), kind);
      assert.equal(await inputs.count(), labels.length);
      assert.equal(await button("Generate password").isVisible(), false);
      if (["Document", "Crypto Wallet", "Medical Record", "SSH Key"].includes(name)) {
        assert.match(await page.locator("#structured-hint").textContent(), /metadata only/i);
      }
      await type.press("Tab");
      assert.equal(await inputs.first().evaluate(el => el === document.activeElement), true);
      assert.equal(await page.locator("#draft-content").evaluate(el => el.scrollWidth <= el.clientWidth), true);
      const values = labels.map((_, index) => " fictional " + index + " ");
      for (const [index, label] of labels.entries()) {
        const input = page.locator("#structured-draft").getByLabel(label.replace("*", ""), { exact: true });
        assert.equal(await input.getAttribute("type"), label.endsWith("*") ? "password" : "text");
        assert.equal(await input.getAttribute("autocomplete"), "off");
        await input.fill(values[index]);
      }
      if (name === "Document") {
        await inputs.last().fill("é".repeat(65));
        await button("Add to sample vault").click();
        assert.equal(await inputs.last().evaluate(el => el === document.activeElement), true);
        await inputs.last().fill(values.at(-1));
      }
      await inputs.last().press("Enter");
      const show = button("Reveal " + name.toLowerCase() + " details");
      await show.waitFor();
      assert.equal(await inputs.count(), 0);
      assert.equal(await page.evaluate(() => window.sentValues.every(v => v === "")), true);
      assert.equal(await mask.isVisible(), true);
      assert.doesNotMatch(await page.locator("body").textContent(), / fictional 0 /);
      await show.press("Enter");
      const hide = button("Hide " + name.toLowerCase() + " details");
      await hide.waitFor();
      assert.deepEqual(await page.locator("#item-fields dd").allTextContents(), values);
      assert.deepEqual(await page.locator("#item-fields dt").allTextContents(), labels.map(l => l.replace("*", "")));
      await hide.press("Space");
      assert.equal(await page.locator("#item-fields").textContent(), "");
      await button("Edit item").click();
      await inputs.first().waitFor();
      assert.equal(await type.isDisabled(), true);
      assert.deepEqual(await inputs.evaluateAll(nodes => nodes.map(el => el.value)), values);
      await inputs.last().fill("revised");
      await button("Save changes").click();
      await show.waitFor();
      assert.equal(await mask.isVisible(), true);
      await show.click();
      await page.locator("#item-fields").getByText("revised").waitFor();
      await button("Edit item").click();
      await button("Remove…").click();
      await button("Remove item").click();
      await page.waitForFunction(() => document.activeElement.id === "search" && !document.querySelector("#items li"));
    }
    await add.click();
    await type.selectOption("sample_wireless_router");
    await inputs.last().fill("discard");
    await page.keyboard.press("Escape");
    await open.waitFor();
    assert.equal(await inputs.count(), 0);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});

test("warm search smoke uses the real renderer and checks keyboard focus before locking", { skip: !playwright }, async () => {
  const browser = await require(playwright).chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 860, height: 580 } });
    const page = await context.newPage();
    page.setDefaultTimeout(3500);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.route("**/*", route => {
      const url = new URL(route.request().url());
      const asset = files[url.pathname];
      if (url.origin !== "https://native-demo.test" || !asset) {
        errors.push(url.pathname);
        return route.abort();
      }
      return route.fulfill({ contentType: asset[1], body: readFileSync(path.join(assets, asset[0])) });
    });
    await page.addInitScript(() => {
      const listeners = [];
      const counts = window.calls = {};
      window.keys = {};
      document.addEventListener("keydown", ({ key }) => {
        window.keys[key] = (window.keys[key] ?? 0) + 1;
      }, true);
      const sample = Array.from({ length: 10_000 }, (_, i) => {
        const n = String(i).padStart(5, "0");
        return { id: "note-" + n, title: "Synthetic title " + n, kind: "secure_note" };
      });
      let session = 0;
      window.__TAURI__ = {
        event: { listen: async (name, handler) => {
          if (name === "demo-locked") listeners.push(handler);
          return () => {};
        } },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") return { session: String(++session) };
          if (command === "demo_lock") {
            setTimeout(() => listeners.forEach(listener => listener({})), 10);
            return null;
          }
          if (command !== "demo_search" || fields.session !== String(session)) throw new Error("invalid command");
          const key = session + "/" + fields.query;
          counts[key] = (counts[key] ?? 0) + 1;
          if (key === "2/title 0998" && window.fault) {
            if (counts[key] > 1) throw new Error("unexpected retry");
            if (window.fault === "stalled") return new Promise(() => {});
            if (window.fault === "error") throw new Error("synthetic failure");
            if (window.fault === "wrong count") return [];
            if (window.fault === "lock") listeners.forEach(listener => listener({}));
            if (window.fault === "focus") document.getElementById("lock").focus();
            if (window.fault === "late") {
              const now = performance.now.bind(performance);
              performance.now = () => now() + 4100;
            }
          }
          return sample.filter(item => item.title.toLowerCase().includes(fields.query)).slice(0, fields.query ? 100 : 32);
        } },
      };
    });
    const script = readFileSync(path.join(assets, "../../src-tauri/src/native_demo/search_smoke.js"), "utf8");
    async function run(fault) {
      await page.goto("https://native-demo.test/");
      await page.evaluate(value => { window.fault = value; }, fault);
      await page.addScriptTag({ content: script });
      await page.waitForFunction(() => document.title.startsWith("DeepHatch search smoke: "), null, { timeout: 60_000 });
    }
    for (const [fault, reason] of [
      ["late", "results deadline"], ["stalled", "results deadline"],
      ["error", "results rejected"], ["wrong count", "results count"],
      ["lock", "results locked"], ["focus", "results focus"],
    ]) {
      await run(fault);
      assert.equal(await page.title(), "DeepHatch search smoke: failed " + reason);
      assert.equal(await page.evaluate(() => window.calls["2/title 0998"]), 1);
      assert.deepEqual(await page.evaluate(() => window.keys), {});
    }
    await run(null);
    const report = JSON.parse((await page.title()).split(": ")[1]);
    assert.equal(report.length, 6);
    assert.equal(report.every(n => Number.isSafeInteger(n) && n >= 0), true);
    assert.deepEqual(await page.evaluate(() => window.calls), {
      "1/synthetic": 220, "1/09999": 220, "1/absent": 220, "2/": 1,
      "2/title 0998": 220, "2/09999": 220, "2/absent": 220,
    });
    assert.deepEqual(await page.evaluate(() => window.keys), { ArrowDown: 660, ArrowUp: 440, Escape: 1 });
    assert.equal(await page.locator("#workspace").isHidden(), true);
    assert.equal(await page.locator("#items li").count(), 0);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});
