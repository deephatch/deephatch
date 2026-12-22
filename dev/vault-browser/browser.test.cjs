const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { mkdtempSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { pathToFileURL } = require("node:url");

const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");

test("the file-based demo stays offline and supports the keyboard-only browse flow", async () => {
  const directory = mkdtempSync(path.join(tmpdir(), "vault-browser-"));
  let browser;
  try {
    const file = path.join(directory, "index.html");
    execFileSync("python3", ["-B", path.join(__dirname, "build_demo.py"), file]);
    browser = await chromium.launch();
    const context = await browser.newContext({ offline: true });
    const page = await context.newPage();
    const remoteRequests = [];
    const errors = [];
    page.on("request", request => {
      if (!request.url().startsWith("file:")) remoteRequests.push(request.url());
    });
    page.on("pageerror", error => errors.push(error.message));
    await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") });
    await page.clock.pauseAt(new Date("2026-01-01T00:01:00Z"));
    await page.goto(pathToFileURL(file).href);

    const focus = () => page.locator(":focus").first();
    const press = key => page.keyboard.press(key);
    const type = value => page.keyboard.insertText(value);
    const text = () => page.getByRole("main").innerText();
    const open = page.getByRole("button", { name: "Open demo vault" });
    const heading = page.getByRole("heading", { name: "Shared title" });
    const list = page.getByRole("list", { name: "Vault items" });
    const search = page.getByRole("searchbox", { name: "Search items" });

    assert.doesNotMatch(await text(), /Shared title|Synthetic detail for/);
    await press("Tab");
    assert.equal(await focus().getAttribute("id"), "scenario");
    await press("Tab");
    assert.equal(await focus().innerText(), "Open demo vault");
    await press("Enter");
    assert.equal(await focus().innerText(), "Loading synthetic items…");
    await page.clock.runFor(100);
    assert.equal(await focus().innerText(), "Loading synthetic items…");
    await press("Tab");
    assert.equal(await focus().innerText(), "Lock demo");
    await press("Enter");
    await page.clock.runFor(500);
    assert.equal(await focus().innerText(), "Open demo vault");
    assert.doesNotMatch(await text(), /Shared title|Loading synthetic items/);
    await press("Enter");
    await page.clock.runFor(500);
    assert.equal(await focus().getAttribute("id"), "search");
    assert.equal(await list.getByRole("button").count(), 5);

    await type("shared");
    assert.deepEqual(await list.getByRole("button").allTextContents(), [
      "Shared titleSecure note · south",
      "Shared titleSecure note · north",
    ]);
    await press("Tab");
    await press("Enter");
    assert.equal(await focus().innerText(), await heading.innerText());
    assert.match(await text(), /Note contents hidden/);
    assert.doesNotMatch(await page.getByRole("main").textContent(), /Synthetic detail for/);
    await press("Tab");
    assert.equal(await focus().innerText(), "Show note contents");
    await press("Space");
    assert.match(await text(), /south note/);
    await press("Tab");
    await press("Enter");
    assert.match(await focus().innerText(), /south/);
    await press("Tab");
    await press("Enter");
    assert.match(await text(), /Note contents hidden/);
    await press("Tab");
    await press("Enter");
    assert.match(await text(), /north note/);
    await press("Tab");
    await press("Tab");
    assert.equal(await focus().innerText(), "Lock demo");
    await press("Enter");
    assert.doesNotMatch(await page.getByRole("main").textContent(), /Shared title|Synthetic detail for/);
    assert.equal(await focus().innerText(), "Open demo vault");
    assert.equal(await page.locator("#search").inputValue(), "");
    assert.equal(await search.count(), 0);

    await press("Enter");
    await page.clock.runFor(500);
    await type("CAFÉ");
    assert.match(await list.innerText(), /Café 東京 🐣/);
    await press("Tab");
    await press("Enter");
    await press("Tab");
    await press("Enter");
    assert.match(await text(), /Mañana, 東京, 🐣/);
    await press("Tab");
    await press("Enter");
    await press("Shift+Tab");
    await press("ControlOrMeta+A");
    await type("missing");
    assert.match(await text(), /No matching items/);
    await press("ControlOrMeta+A");
    await type("card");
    await press("Tab");
    await press("Enter");
    assert.match(await text(), /Card details are unavailable in this demo/);
    assert.equal(await page.getByRole("button", { name: "Show note contents" }).count(), 0);
    await press("Tab");
    await press("Enter");
    await press("Tab");
    await press("Tab");
    await press("Enter");

    await page.getByLabel("Fixture scenario").selectOption("empty");
    await press("Enter");
    await page.clock.runFor(500);
    assert.match(await text(), /This demo vault is empty/);
    assert.equal(await focus().innerText(), "Lock demo");
    await press("Enter");

    await page.getByLabel("Fixture scenario").selectOption("error");
    await press("Enter");
    await page.clock.runFor(500);
    await page.getByRole("alert").getByText("Couldn’t load the demo vault.").waitFor();
    assert.equal(await focus().innerText(), "Open demo vault");
    assert.equal(await open.isVisible(), true);
    assert.deepEqual(remoteRequests, []);
    assert.deepEqual(errors, []);
  } finally {
    await browser?.close();
    rmSync(directory, { recursive: true, force: true });
  }
});
