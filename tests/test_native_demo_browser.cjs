const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");

const playwright = process.env.PLAYWRIGHT_MODULE;
const assets = path.join(__dirname, "../dev/native-demo");
const files = {
  "/": ["index.html", "text/html"],
  "/app.js": ["app.js", "text/javascript"],
  "/style.css": ["style.css", "text/css"],
};

test("packaged renderer supports keyboard selection and clears the DOM on lock", { skip: !playwright }, async () => {
  const { chromium } = require(playwright);
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext({ offline: true, viewport: { width: 860, height: 580 } });
    const page = await context.newPage();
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
      const rows = [
        { id: "synthetic-note-north", title: "Shared title", kind: "secure_note" },
        { id: "synthetic-note-south", title: "Shared title", kind: "secure_note" },
        { id: "synthetic-card", title: "Sample card", kind: "card" },
        { id: "synthetic-note-unicode", title: "Café 東京 🐣", kind: "secure_note" },
        { id: "synthetic-identity", title: "Sample identity", kind: "identity" },
      ];
      let selected;
      let resolveReveal;
      const ipc = window.fixture = { holdReveal: false, release: () => resolveReveal?.() };
      window.__TAURI__ = {
        event: { listen: async () => {} },
        core: { async invoke(command, fields) {
          if (command === "demo_unlock") return { session: "synthetic-session" };
          if (command === "demo_search") {
            return rows.filter(row => row.title.toLowerCase().includes(fields.query.toLowerCase()));
          }
          if (command === "demo_select") selected = rows.find(row => row.id === fields.id);
          if (command === "demo_reveal") {
            const detail = { ...selected, note: "Synthetic detail for " + selected.id, fields: [] };
            if (ipc.holdReveal) await new Promise(resolve => { resolveReveal = resolve; });
            return detail;
          }
          if (command === "demo_lock") selected = null;
        } },
      };
    });

    await page.goto("https://native-demo.test/");
    const query = page.getByRole("searchbox", { name: "Search item titles" });
    const open = page.getByRole("button", { name: "Unlock sample vault" });
    const focused = page.locator(":focus");
    const reveal = page.getByRole("button", { name: "Reveal note" });
    const list = page.getByRole("list", { name: "Vault items" });
    await open.waitFor();
    await page.waitForFunction(() => document.activeElement?.id === "unlock");
    await page.keyboard.press("Enter");
    await query.waitFor();
    await page.waitForFunction(() => document.activeElement?.id === "search");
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
    await page.keyboard.press("Enter");
    await page.getByText("Synthetic detail for synthetic-note-south", { exact: true }).waitFor();
    await page.keyboard.press("Enter");
    assert.doesNotMatch(await page.locator("body").textContent(), /Synthetic detail/);

    await page.evaluate(() => { window.fixture.holdReveal = true; });
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Cancel reveal" }).waitFor();
    await page.keyboard.press("Escape");
    await open.waitFor();
    await page.evaluate(() => window.fixture.release());
    await page.waitForFunction(() => document.activeElement?.id === "unlock");
    assert.doesNotMatch(await page.locator("body").textContent(), /Shared title|Synthetic detail/);
    assert.equal(await page.locator("#search").inputValue(), "");

    await open.click();
    await query.fill("card");
    await list.getByText("Sample card").click();
    await page.getByText("Card details are unavailable in this sample vault.").waitFor();
    assert.equal(await reveal.count(), 0);
    await query.fill("absent");
    await page.getByText("No items match this search.").waitFor();
    await page.setViewportSize({ width: 450, height: 650 });
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 450);
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await open.waitFor();
    assert.doesNotMatch(await page.locator("body").textContent(), /Sample card|Shared title/);
    assert.deepEqual(unexpectedRequests, []);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});
