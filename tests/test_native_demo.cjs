const assert = require("node:assert/strict");
const { test } = require("node:test");

const notes = [
  { id: "synthetic-note-north", title: "Shared title", kind: "secure_note" },
  { id: "synthetic-note-south", title: "Shared title", kind: "secure_note" },
  { id: "synthetic-card", title: "Sample card", kind: "card" },
];

function deferred() {
  let resolve;
  const promise = new Promise(done => { resolve = done; });
  return { promise, resolve };
}

const settled = () => new Promise(resolve => setImmediate(resolve));

async function fixture(overrides = {}, allowImport = false, editor = {}) {
  const { createDemoSession } = await import("../dev/native-demo/app.js");
  const commands = [];
  const focus = [];
  let latest;
  let revoked;
  let clock = 0;
  const client = createDemoSession({
    invoke(command, fields) {
      commands.push({ command, fields });
      if (overrides[command]) return overrides[command](fields);
      if (command === "demo_unlock") return { session: "synthetic-session" };
      if (command === "demo_search") return notes;
      if (command === "demo_reveal") return { ...notes[0], note: "Synthetic north detail", fields: [] };
    },
    async listen(name, callback) {
      assert.equal(name, "demo-locked");
      revoked = callback;
      if (overrides.listen) await overrides.listen();
    },
  }, {
    allowImport, ...editor,
    render(state, bridge) { latest = { ...state, ...bridge }; },
    focus(id) { focus.push(id); },
  }, () => clock);
  const started = client.start();
  return {
    client, started, commands, focus, state: () => latest, revoke: payload => revoked({ payload }),
    advance: amount => { clock += amount; },
  };
}

test("native listener gates unlock and the unlocked view publishes summaries only", async () => {
  const gate = deferred();
  const f = await fixture({ listen: () => gate.promise });
  await f.client.unlock();
  assert.equal(f.state().phase, "locked");
  assert.equal(f.commands.length, 0);
  gate.resolve();
  await f.started;
  await f.client.unlock();
  await settled();
  assert.equal(f.state().phase, "open");
  assert.deepEqual(f.state().rows, notes);
  assert.equal(f.focus.at(-1), "search");
  await f.client.select(notes[0].id);
  assert.equal(f.state().detail, "ready");
  assert.equal(f.state().note, "");
  await f.client.toggleReveal();
  assert.equal(f.state().note, "Synthetic north detail");
  await f.client.toggleReveal();
  assert.equal(f.state().note, "");
  await f.client.select(notes[2].id);
  await f.client.toggleReveal();
  assert.equal(f.state().reveal, "error");
  assert.deepEqual(f.state().fields, []);
});

test("searches serialize native visibility, coalesce older queries, and can be retried", async () => {
  const delayed = deferred();
  let shouldFail = true;
  let visible;
  const f = await fixture({ demo_search({ query }) {
    if (query === "shared") return delayed.promise.then(rows => { visible = rows; return rows; });
    if (query === "card" && shouldFail) throw new Error("synthetic internal diagnostic");
    visible = query === "card" ? [notes[2]] : [];
    return visible;
  } });
  await f.started;
  await f.client.unlock();
  await settled();
  const earlier = f.client.search("shared");
  await settled();
  const intermediate = f.client.search("discard");
  const latest = f.client.search("card");
  await settled();
  assert.deepEqual(f.commands.filter(item => item.command === "demo_search")
    .map(item => item.fields.query), ["", "shared"]);
  delayed.resolve(notes.slice(0, 2));
  await Promise.all([earlier, intermediate, latest]);
  assert.equal(f.state().search, "error");
  assert.equal(f.state().query, "card");
  shouldFail = false;
  await f.client.retrySearch();
  assert.deepEqual(f.state().rows, [notes[2]]);
  assert.deepEqual(visible, [notes[2]]);
  assert.equal(f.state().query, "card");
});

test("a newer search runs after the pending native selection it invalidates", async () => {
  const earlier = deferred();
  let nativeSelection = null;
  const f = await fixture({
    demo_select: ({ id }) => earlier.promise.then(() => { nativeSelection = id; }),
    demo_search: () => { nativeSelection = null; return notes; },
  });
  await f.started;
  await f.client.unlock();
  await settled();
  const select = f.client.select(notes[0].id);
  await settled();
  const search = f.client.search("shared");
  await settled();
  assert.equal(f.commands.at(-1).command, "demo_select");
  earlier.resolve();
  await Promise.all([select, search]);
  assert.equal(f.commands.at(-1).command, "demo_search");
  assert.equal(nativeSelection, null);
  assert.equal(f.state().selected, null);
});

test("native selections are ordered and a detail for a different ID is rejected", async () => {
  const earlier = deferred();
  const f = await fixture({ demo_select: ({ id }) => id === notes[0].id && earlier.promise });
  await f.started;
  await f.client.unlock();
  await settled();
  const first = f.client.select(notes[0].id);
  await Promise.resolve();
  const second = f.client.select(notes[1].id);
  await Promise.resolve();
  assert.equal(f.commands.filter(item => item.command === "demo_select").length, 1);
  earlier.resolve();
  await Promise.all([first, second]);
  assert.equal(f.state().selected.id, notes[1].id);
  await f.client.toggleReveal(); // Fake returns the north detail when south is selected.
  assert.equal(f.state().reveal, "error");
  assert.equal(f.state().note, "");
});

test("escape lock and native revocation discard delayed items and details", async () => {
  const reveal = deferred();
  const f = await fixture({ demo_reveal: () => reveal.promise });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(notes[0].id);
  const pending = f.client.toggleReveal();
  f.revoke();
  assert.equal(f.state().phase, "locked");
  assert.equal(f.state().rows.length, 0);
  assert.equal(f.state().selected, null);
  assert.equal(f.focus.at(-1), "unlock");
  reveal.resolve({ ...notes[0], note: "Late note", fields: [] });
  await pending;
  assert.equal(f.state().note, "");
  assert.equal(f.commands.filter(item => item.command === "demo_lock").length, 0);

  const search = deferred();
  const g = await fixture({ demo_search: () => search.promise });
  await g.started;
  await g.client.unlock();
  await settled();
  await g.client.lock();
  search.resolve(notes);
  await settled();
  assert.equal(g.state().phase, "locked");
  assert.equal(g.state().rows.length, 0);
  assert.equal(g.state().query, "");
  assert.deepEqual(g.commands.at(-1), { command: "demo_lock", fields: { session: null } });
});

test("wake checks precede asynchronous rendering and pending unlock is revocable", async () => {
  const search = deferred();
  const f = await fixture({ demo_search: () => search.promise });
  await f.started;
  await f.client.unlock();
  await settled();
  f.advance(3000);
  search.resolve(notes);
  await settled();
  assert.equal(f.state().phase, "locked");
  assert.equal(f.state().note, "");
  assert.equal(f.state().rows.length, 0);
  assert.equal(f.commands.at(-1).command, "demo_lock");

  const unlock = deferred();
  const g = await fixture({ demo_unlock: () => unlock.promise });
  await g.started;
  const opening = g.client.unlock();
  assert.equal(g.state().phase, "opening");
  await g.client.lock();
  unlock.resolve({ session: "expired" });
  await opening;
  assert.equal(g.state().phase, "locked");
  assert.deepEqual(g.commands.map(item => item.command), ["demo_unlock", "demo_lock", "demo_lock"]);
  assert.deepEqual(g.commands.at(-1), { command: "demo_lock", fields: { session: "expired" } });

  const sleeping = deferred();
  const h = await fixture({ demo_unlock: () => sleeping.promise });
  await h.started;
  const beforeWake = h.client.unlock();
  h.advance(3000);
  sleeping.resolve({ session: "before-wake" });
  await beforeWake;
  assert.equal(h.state().phase, "locked");
  assert.deepEqual(h.commands.at(-1), { command: "demo_lock", fields: { session: "before-wake" } });
});

test("late unlock cleanup is scoped and leaves a newer session open", async () => {
  const oldUnlock = deferred();
  let attempts = 0;
  let nativeSession = null;
  const f = await fixture({
    demo_unlock() {
      if (++attempts === 1) return oldUnlock.promise;
      nativeSession = "fresh-session";
      return { session: nativeSession };
    },
    demo_lock({ session }) {
      if (session === null || session === nativeSession) nativeSession = null;
      else throw new Error("stale native token");
    },
  });
  await f.started;
  const opening = f.client.unlock();
  f.revoke();
  await f.client.unlock();
  assert.equal(nativeSession, "fresh-session");
  oldUnlock.resolve({ session: "expired" });
  await opening;
  assert.equal(f.state().phase, "open");
  assert.equal(nativeSession, "fresh-session");
  assert.deepEqual(f.commands.at(-1), { command: "demo_lock", fields: { session: "expired" } });
});

test("hiding during reveal removes its content even if the response later arrives", async () => {
  const reveal = deferred();
  const f = await fixture({ demo_reveal: () => reveal.promise });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(notes[0].id);
  const queued = f.client.toggleReveal();
  assert.equal(f.state().reveal, "loading");
  await f.client.toggleReveal();
  reveal.resolve({ ...notes[0], note: "Late hidden note", fields: [] });
  await queued;
  assert.equal(f.state().reveal, "hidden");
  assert.equal(f.state().note, "");
});


test("repeated native locks clear local input, in-flight bytes and revealed details", async () => {
  const late = deferred();
  let password = new Uint8Array([1, 2]);
  let cleared = 0;
  let first = true;
  const f = await fixture({
    demo_unlock: () => {
      if (!first) return { session: "fresh" };
      first = false;
      return late.promise;
    },
  }, false, { takePassword: () => password, clearPassword: () => cleared++ });
  await f.started;
  const pending = f.client.unlock();
  f.revoke();
  f.revoke();
  assert.equal(cleared, 2);
  assert.deepEqual([...password], [0, 0]);
  late.resolve({ session: "stale" });
  await pending;
  assert.equal(f.state().phase, "locked");
  password = new Uint8Array([3]);
  await f.client.unlock();
  await settled();
  await f.client.select(notes[0].id);
  await f.client.toggleReveal();
  assert.equal(f.state().note, "Synthetic north detail");
  f.revoke();
  assert.equal(f.state().phase, "locked");
  assert.equal(f.state().note, "");
  assert.deepEqual(f.state().rows, []);
  assert.equal(f.state().selected, null);
});

test("native timeout drops a pending unlock and ignores its late result", async () => {
  const gate = deferred();
  const f = await fixture({ demo_unlock: () => gate.promise });
  await f.started;
  const pending = f.client.unlock();
  f.revoke("timeout");
  gate.resolve({ session: "expired" });
  await pending;
  assert.equal(f.state().phase, "locked");
  assert.equal(f.state().notice, "Sign-in timed out. Try again.");
  assert.equal(f.commands.at(-1).command, "demo_lock");
  assert.deepEqual(f.commands.at(-1).fields, { session: "expired" });
  assert.equal(f.focus.at(-1), "unlock");
});

test("structured details are selection-bound and cleared on hide, search, timeout and late replies", async () => {
  const card = notes[2];
  const detail = { ...card, note: "", fields: [{ label: "Holder", value: "Example" }] };
  const gate = deferred();
  let delayed = false;
  const f = await fixture({ demo_reveal: () => delayed ? gate.promise : detail });
  await f.started;
  await f.client.unlock();
  await settled();
  for (const clear of [
    () => f.client.toggleReveal(), () => f.client.select(card.id),
    () => f.client.search(""), () => f.revoke("timeout"),
  ]) {
    await f.client.select(card.id);
    assert.deepEqual(f.state().fields, []);
    await f.client.toggleReveal();
    assert.deepEqual(f.state().fields, detail.fields);
    await clear();
    assert.deepEqual(f.state().fields, []);
  }
  await f.client.unlock();
  await settled();
  delayed = true;
  await f.client.select(card.id);
  const pending = f.client.toggleReveal();
  await f.client.select(notes[0].id);
  gate.resolve(detail);
  await pending;
  assert.deepEqual(f.state().fields, []);
  assert.equal(f.state().reveal, "hidden");
});

test("malformed or mismatched field payloads never reach the view", async () => {
  let payload;
  const f = await fixture({ demo_reveal: () => ({ ...notes[2], fields: [], note: "", ...payload }) });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(notes[2].id);
  for (payload of [
    { kind: "identity" }, { id: "other" }, { note: "unexpected" }, { fields: null },
    { fields: Array(33).fill({ label: "Name", value: "Example" }) },
    { fields: [{ label: "", value: "Example" }] }, { fields: [{ label: "Name", value: 1 }] },
    { fields: [{ label: "Name", value: "é".repeat(257) }] },
  ]) {
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "error");
    assert.deepEqual(f.state().fields, []);
    assert.equal(f.state().note, "");
  }
});

function importPlan({ source = "one_password" } = {}) {
  const one = source === "one_password";
  const note = { kind: "secure_note", mapping: "secure_note", omissions: [] };
  const login = { kind: "login", mapping: "review", omissions: one ?
    ["credentials", "history", "hotp", "passkey"] : ["credentials", "totp", "passkey"] };
  const unsupported = { kind: one ? "card" : "identity", mapping: "unsupported",
    omissions: one ? ["inactive", "unsupported_type"] : ["unsupported_type"] };
  const review = { kind: "secure_note", mapping: "review", omissions: [one ? "files" : "custom_fields"] };
  const rows = one ? [note, login, unsupported, review] : [login, note, review, unsupported];
  for (const kind of ["card", "identity", "login"]) rows.push({ kind, mapping: kind, omissions: [] });
  return {
    preview: "a".repeat(32),
    rows: rows.map((row, i) => ({ ...row, ordinal: i + 1, imported: false, collision: false })),
  };
}

test("ordinary sample cannot preview and malformed decisions cannot enable import", async () => {
  const ordinary = await fixture();
  await ordinary.started;
  await ordinary.client.unlock();
  await ordinary.client.previewImport("one_password");
  assert.equal(ordinary.commands.some(c => c.command.startsWith("demo_import")), false);
  for (const change of [
    plan => { plan.rows[0].omissions.push("files"); },
    plan => { plan.rows[1].title = "private"; },
    plan => { plan.rows[1].omissions = ["unknown"]; },
    plan => { plan.rows[2].ordinal = 1; },
    plan => { plan.rows.pop(); },
    plan => { plan.preview = ""; },
    plan => { plan.imported = true; },
    plan => { plan.rows[5].imported = "true"; },
    plan => { delete plan.rows[0].collision; },
    plan => { plan.rows[4].collision = "true"; },
    plan => { plan.rows[1].collision = true; },
    plan => { plan.rows[4].collision = plan.rows[4].imported = true; },
    plan => { plan.rows[3].imported = true; },
    plan => { plan.rows[4].kind = "identity"; },
    plan => { plan.rows[5].mapping = "review"; },
    plan => { plan.rows[1].mapping = "login"; plan.rows[1].omissions = []; },
    plan => { plan.rows[6].mapping = "review"; },
    plan => { plan.rows[6].omissions = ["credentials"]; },
    plan => { plan.rows[6].password = "private"; },
    plan => { plan.rows[3].mapping = "secure_note"; plan.rows[3].omissions = []; },
  ]) {
    const plan = importPlan();
    change(plan);
    const f = await fixture({ demo_import_preview: () => plan }, true);
    await f.started;
    await f.client.unlock();
    await f.client.previewImport("one_password");
    assert.equal(f.state().importPlan.phase, "error");
    assert.equal(f.state().importPlan.rows, undefined);
    await f.client.confirmImport([5]);
    assert.equal(f.commands.some(c => c.command === "demo_import_note"), false);
  }
});

test("sign-in warnings require exact markers on the blocked Login for each source", async () => {
  for (const source of ["one_password", "bitwarden"]) {
    const one = source === "one_password";
    for (const change of [
      null,
      row => row.omissions.pop(),
      row => row.omissions.splice(-2, 1),
      row => row.omissions.splice(0, 1),
      row => row.omissions.reverse(),
      row => row.omissions.push("passkey"),
      row => row.omissions.push("files"),
      row => { row.omissions[row.omissions.length - 2] = one ? "totp" : "hotp"; },
      row => { row.omissions[0] = { credentials: "private" }; },
      (row, rows) => { rows[2].omissions.push("passkey"); },
      (row, rows) => { rows[3].omissions.push(one ? "hotp" : "totp"); },
      (row, rows) => { rows[6].omissions.push("passkey"); },
      (row, rows) => { Object.assign(rows[3], { kind: "login", mapping: "review", omissions: [...row.omissions] }); },
    ]) {
      const plan = importPlan({ source });
      const valid = change === null;
      if (change) change(plan.rows[one ? 1 : 0], plan.rows);
      const f = await fixture({ demo_import_preview: () => plan }, true);
      await f.started;
      await f.client.unlock();
      await f.client.previewImport(source);
      assert.equal(f.state().importPlan.phase, valid ? "ready" : "error");
      if (!valid) assert.equal(f.state().importPlan.rows, undefined);
      await f.client.confirmImport([one ? 2 : 1]);
      if (!valid) await f.client.confirmImport([5]);
      assert.equal(f.commands.some(c => c.command === "demo_import_note"), false);
    }
  }
});

test("a late preview or confirmation cannot cross a close, lock or replacement session", async () => {
  const stale = deferred();
  const save = deferred();
  const f = await fixture({
    demo_import_preview: ({ source }) => source === "one_password" ? stale.promise : importPlan({ source }),
    demo_import_note: () => save.promise,
  }, true);
  await f.started;
  await f.client.unlock();
  const old = f.client.previewImport("one_password");
  await settled();
  f.client.closeImport();
  stale.resolve(importPlan());
  await old;
  assert.equal(f.state().importPlan, null);
  await f.client.previewImport("bitwarden");
  const pending = f.client.confirmImport([5, 7]);
  await f.client.confirmImport([6]);
  await settled();
  assert.equal(f.commands.filter(c => c.command === "demo_import_note").length, 1);
  f.revoke("timeout");
  const pendingFields = f.commands.find(c => c.command === "demo_import_note").fields;
  assert.equal(pendingFields.preview, "");
  assert.equal(pendingFields.session, "");
  await f.client.unlock();
  save.resolve(["session-record-" + "a".repeat(32), "session-record-" + "b".repeat(32)]);
  await pending;
  assert.equal(f.state().importPlan, undefined);
  assert.equal(f.state().selected, null);
  assert.equal(f.commands.some(c => c.command === "demo_select"), false);
});

test("sample login requires offline mode, explicit reveal and the current selection", async () => {
  const login = { id: "synthetic-login", title: "Sample login", kind: "sample_login" };
  const fields = ["Website", "Username", "Password"].map(label => ({ label, value: "test-" + label }));
  let result = { ...login, fields, note: "" };
  const overrides = { demo_search: () => [login], demo_reveal: () => result };
  const live = await fixture(overrides);
  await live.started;
  await live.client.unlock();
  await settled();
  assert.equal(live.state().search, "error");
  const f = await fixture(overrides, false, { allowNotes: true });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(login.id);
  await f.client.beginEdit();
  f.client.requestRemoval(true);
  await f.client.removeItem();
  assert.equal(f.state().composer, undefined);
  assert.equal(f.commands.some(({ command }) => ["demo_begin_edit", "demo_delete_item"].includes(command)), false);
  assert.deepEqual(f.state().fields, []);
  assert.equal(f.commands.some(command => command.command === "demo_reveal"), false);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, fields);
  await f.client.select(login.id);
  assert.deepEqual(f.state().fields, []);
  result = { ...login, fields: fields.slice(0, 2), note: "" };
  await f.client.toggleReveal();
  assert.equal(f.state().reveal, "error");
  assert.deepEqual(f.state().fields, []);
  const delayed = deferred();
  result = delayed.promise;
  const pending = f.client.toggleReveal();
  f.revoke();
  delayed.resolve({ ...login, fields, note: "" });
  await pending;
  assert.equal(f.state().phase, "locked");
  assert.deepEqual(f.state().fields, []);
});

test("standalone Password is a temporary, offline-only record with one explicit reveal", async () => {
  const item = { id: "session-record-" + "a".repeat(32), kind: "sample_password", title: "Spare" };
  const password = { label: "Password", value: " fictional secret " };
  for (const [allowNotes, row] of [[false, item], [true, { ...item, id: "synthetic-login" }],
    [true, { ...item, password: "unexpected" }]]) {
    const f = await fixture({ demo_search: () => [row] }, false, { allowNotes });
    await f.started;
    await f.client.unlock();
    await settled();
    assert.equal(f.state().search, "error");
  }
  let fields = [password];
  const f = await fixture({
    demo_search: () => [item],
    demo_reveal: () => ({ ...item, note: "", fields }),
  }, true, { allowNotes: true, allowOtp: true });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(item.id);
  await f.client.toggleOtp();
  assert.equal(f.commands.some(c => ["demo_totp", "demo_reveal"].includes(c.command)), false);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, [password]);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, []);
  for (fields of [[], [password, password], [{ ...password, label: "Username" }],
    [{ ...password, value: " " }], [{ ...password, value: "é".repeat(65) }], [{ ...password, extra: "x" }]]) {
    await f.client.select(item.id);
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "error");
    assert.deepEqual(f.state().fields, []);
  }
});

test("temporary login requires a session record, ignores OTP and discards late edits", async () => {
  const item = { id: "session-record-" + "a".repeat(32), title: "Practice", kind: "sample_login" };
  for (const [allowNotes, row] of [[false, item], [true, { ...item, id: "session-note-" + "a".repeat(32) }],
    [true, { ...item, password: "forbidden" }], [true, { ...item, id: "untrusted" }]]) {
    const f = await fixture({ demo_search: () => [row] }, false, { allowNotes });
    await f.started;
    await f.client.unlock();
    await settled();
    assert.equal(f.state().search, "error");
  }
  for (const delayed of [false, true]) {
    const loaded = [];
    const edit = deferred();
    const f = await fixture({ demo_search: () => [item], demo_begin_edit: () => edit.promise }, true,
      { allowNotes: true, allowOtp: true, fillEdit: draft => loaded.push(draft.title) });
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.select(item.id);
    await f.client.toggleOtp();
    assert.equal(f.commands.some(c => c.command === "demo_totp"), false);
    const pending = f.client.beginEdit();
    await settled();
    assert.equal(f.commands.some(c => c.command === "demo_begin_edit"), true);
    if (delayed) f.revoke();
    edit.resolve({ title: item.title, kind: item.kind, revision: "c".repeat(32),
      record: { kind: item.kind, website: delayed ? "garden" : "invalid.site", username: "test", password: "temporary" } });
    await pending;
    assert.deepEqual(loaded, []);
    assert.equal(delayed ? f.state().phase : f.state().composer, delayed ? "locked" : "error");
  }
});

test("edit selection, revision and delayed replies cannot cross lock", async () => {
  const item = { id: "session-note-" + "b".repeat(32), title: "Example", kind: "secure_note" };
  const response = { revision: "a".repeat(32), kind: item.kind, title: item.title, note: "Example body" };
  for (const phase of ["opening", "saving", "removing", "malformed"]) {
    const pending = deferred();
    const loaded = [];
    const f = await fixture({
      demo_search: () => [item, notes[0]],
      demo_begin_edit: () => phase === "opening" ? pending.promise :
        phase === "malformed" ? { ...response, title: "Wrong selection" } : response,
      demo_update_item: () => pending.promise,
      demo_delete_item: () => pending.promise,
    }, false, {
      allowNotes: true, fillEdit: draft => loaded.push(draft.title),
      readDraft: () => ({ title: "Changed", note: "Changed example" }),
    });
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.select(notes[0].id);
    await f.client.beginEdit();
    assert.equal(f.commands.some(c => c.command === "demo_begin_edit"), false);
    await f.client.select(item.id);
    let request = f.client.beginEdit();
    await settled();
    if (phase === "malformed") {
      assert.equal(f.state().composer, "error");
      assert.deepEqual(loaded, []);
      continue;
    }
    if (phase !== "opening") {
      assert.deepEqual(loaded, ["Example"]);
      await f.client.removeItem();
      assert.equal(f.commands.some(c => c.command === "demo_delete_item"), false);
      if (phase === "removing") f.client.requestRemoval(true);
      request = phase === "removing" ? f.client.removeItem() : f.client.saveNote();
      await settled();
    }
    f.revoke("timeout");
    if (phase !== "opening") {
      const fields = f.commands.at(-1).fields;
      assert.equal(fields.revision, "");
      assert.equal(fields.session, "");
    }
    await f.client.unlock();
    pending.resolve(phase === "opening" ? response : phase === "saving" ? item.id : null);
    await request;
    assert.equal(f.state().composer, undefined);
    assert.equal(f.state().selected, null);
    if (phase === "opening") assert.deepEqual(loaded, []);
  }
});

test("copy requires a temporary note edit, distinct title and a fresh reply ID", async () => {
  const source = { id: "session-note-" + "a".repeat(32), title: "Original", kind: "secure_note" };
  const neighbor = { ...source, id: "session-note-" + "b".repeat(32), title: "Neighbor" };
  const fresh = "session-note-" + "c".repeat(32);
  for (const outcome of [source.id, neighbor.id, "invalid", "late"]) {
    const pending = deferred();
    const sent = [];
    let title = "  ORIGINAL  ";
    let rejected = 0;
    const f = await fixture({
      demo_search: () => [source, neighbor, notes[0]],
      demo_begin_edit: () => ({ title: source.title, note: "First", kind: source.kind, revision: "d".repeat(32) }),
      demo_copy_note: fields => { sent.push({ ...fields }); return pending.promise; },
    }, false, {
      allowNotes: true, fillEdit() {}, requireCopyTitle() { rejected++; },
      readDraft: () => ({ title, note: "Separate" }),
    });
    await f.started;
    await f.client.unlock();
    await settled();
    f.client.beginNote();
    await f.client.copyNote();
    f.client.cancelNote();
    await f.client.select(notes[0].id);
    await f.client.beginEdit();
    await f.client.copyNote();
    await f.client.select(source.id);
    await f.client.beginEdit();
    await f.client.copyNote();
    assert.equal(rejected, 1);
    assert.deepEqual(sent, []);
    title = "Separate title";
    const copying = f.client.copyNote();
    await f.client.copyNote();
    await f.client.saveNote();
    await settled();
    assert.deepEqual(sent, [{ id: source.id, session: "synthetic-session", revision: "d".repeat(32),
      title, note: "Separate" }]);
    const payload = f.commands.at(-1).fields;
    if (outcome === "late") {
      f.revoke("timeout");
      assert.deepEqual([payload.session, payload.revision, payload.title, payload.note], ["", "", "", ""]);
      await f.client.unlock();
    }
    pending.resolve(outcome === "late" ? fresh : outcome);
    await copying;
    assert.equal(f.state().composer, outcome === "late" ? undefined : "error");
    assert.equal(f.state().selected?.id, outcome === "late" ? undefined : source.id);
    assert.deepEqual([payload.session, payload.revision, payload.title, payload.note], ["", "", "", ""]);
    assert.equal(f.commands.some(c => ["demo_update_item", "demo_create_note"].includes(c.command)), false);
  }
});

const sampleLogin = { id: "synthetic-login", title: "Sample login", kind: "sample_login" };
const sampleCode = { code: "004201", expires_at_ms: 30000 };

async function otpFixture(reply, view = {}) {
  const f = await fixture({
    demo_search: () => [sampleLogin, notes[0]],
    demo_totp: reply,
  }, true, { allowNotes: true, allowOtp: true, ...view });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(sampleLogin.id);
  return f;
}

test("one-time codes require an opted-in built-in Login and explicit reveal", async () => {
  const disabled = await otpFixture(() => sampleCode, { allowOtp: false });
  await disabled.client.toggleOtp();
  assert.equal(disabled.commands.some(c => c.command === "demo_totp"), false);
  const f = await otpFixture(() => sampleCode);
  assert.equal(f.commands.some(c => c.command === "demo_totp"), false);
  await f.client.select(notes[0].id);
  await f.client.toggleOtp();
  assert.equal(f.commands.some(c => c.command === "demo_totp"), false);
  await f.client.select(sampleLogin.id);
  await f.client.toggleOtp();
  assert.deepEqual(f.commands.at(-1), {
    command: "demo_totp", fields: { session: "synthetic-session", id: sampleLogin.id },
  });
  assert.equal(f.state().otp.seconds, 30);
  assert.equal(f.state().otp.code, sampleCode.code);
  assert.deepEqual(f.state().fields, []);
  f.advance(1000);
  f.client.pulse();
  assert.equal(f.state().otp.seconds, 29);
  await f.client.toggleOtp();
  assert.equal(f.state().otp, undefined);
});

test("expiry clears digits without renewal, including a hide click at the boundary", async () => {
  for (const action of ["pulse", "hide", "timer"]) {
    let expire;
    const f = await otpFixture(() => sampleCode, {
      scheduleExpiry(ms, callback) {
        assert.equal(ms, 30000);
        expire = callback;
      },
    });
    await f.client.toggleOtp();
    for (let n = 0; n < 29; n++) {
      f.advance(1000);
      f.client.pulse();
    }
    assert.equal(f.state().otp.seconds, 1);
    f.advance(1000);
    if (action === "timer") expire();
    if (action === "pulse") f.client.pulse();
    if (action === "hide") await f.client.toggleOtp();
    assert.equal(f.state().otp?.code, undefined);
    assert.equal(f.commands.filter(c => c.command === "demo_totp").length, 1);
  }
});

test("clock rollback locks the vault and delayed code results cannot cross state changes", async () => {
  for (const change of ["rollback", "hide", "reselect", "search", "details", "lock", "expiry"]) {
    const gate = deferred();
    const f = await otpFixture(() => gate.promise);
    const pending = f.client.toggleOtp();
    if (change === "rollback") f.advance(-1);
    if (change === "hide") await f.client.toggleOtp();
    if (change === "reselect") await f.client.select(sampleLogin.id);
    if (change === "search") await f.client.search("");
    if (change === "details") await f.client.toggleReveal();
    if (change === "lock") f.revoke();
    if (change === "expiry") {
      for (let n = 0; n < 30; n++) { f.advance(1000); f.client.pulse(); }
    }
    gate.resolve(sampleCode);
    await pending;
    assert.equal(f.state().otp?.code, undefined);
    if (change === "rollback") assert.equal(f.state().phase, "locked");
  }
});

test("reject malformed, extra, off-period or expired replies without rendering diagnostics", async () => {
  let reply;
  const f = await otpFixture(() => reply);
  for (reply of [
    null, { ...sampleCode, extra: "private" }, { ...sampleCode, code: 123456 },
    { ...sampleCode, code: "12345" }, { ...sampleCode, code: "1234567" },
    { ...sampleCode, code: "<b>42" }, { ...sampleCode, code: "１２３４５６" },
    ...[0, -30000, 29999, 60000, "30000", NaN].map(expires_at_ms => ({ ...sampleCode, expires_at_ms })),
  ]) {
    await f.client.toggleOtp();
    assert.deepEqual(f.state().otp, { phase: "error" });
  }
});

test("a superseded expiry callback cannot clear a new display, and rollback purges it", async () => {
  const timers = [];
  const f = await otpFixture(() => sampleCode, {
    scheduleExpiry(ms, callback) {
      const timer = { callback, canceled: false };
      timers.push(timer);
      return () => { timer.canceled = true; };
    },
  });
  await f.client.toggleOtp();
  await f.client.toggleOtp();
  assert.equal(timers[0].canceled, true);
  await f.client.toggleOtp();
  timers[0].callback();
  assert.equal(f.state().otp.phase, "visible");
  f.advance(1000);
  f.client.pulse();
  f.advance(-1);
  f.client.pulse();
  assert.equal(f.state().phase, "locked");
  assert.equal(f.state().otp, undefined);
  assert.equal(timers[1].canceled, true);
});

test("guide rejects extra identifiers, blocks hidden preview actions and drops late replies", async () => {
  const late = deferred();
  let response = {
    categories: Array.from({length: 24}, (_, i) => ({
      label: i === 23 ? "Unknown category" : i === 22 ? "Custom category" : "Example " + i,
      examples: i === 23 ? [] : ["Website", "Username", "Password"].map(label => ({ label, value: "Not included" })),
      action: "Check", display: "None", creation: "None", preservation: "None", backend: "None",
    })),
    checks: Array.from({length: 6}, (_, i) => ({ label: "Check " + i, action: "Verify" })),
  };
  response.categories[0].source_id = "forbidden";
  const f = await fixture({ demo_import_preview: importPlan, demo_import_guide: () => response }, true);
  await f.started;
  await f.client.unlock();
  await f.client.previewImport("bitwarden");
  await f.client.showGuide();
  assert.equal(f.state().importPlan.guide.phase, "error");
  assert.doesNotMatch(JSON.stringify(f.state()), /forbidden/);
  await f.client.confirmImport([5]);
  await f.client.previewImport("one_password");
  assert.equal(f.commands.some(c => c.command === "demo_import_note"), false);
  f.client.backToPreview();
  assert.equal(f.state().importPlan.source, "bitwarden");
  delete response.categories[0].source_id;
  const valid = response;
  await f.client.showGuide();
  assert.equal(f.state().importPlan.guide.phase, "ready");
  f.client.backToPreview();
  for (const mutate of [
    categories => { categories[23].examples = categories[0].examples; },
    categories => { categories[22].examples = []; },
    categories => { categories[1].examples[0].secret = "forbidden"; },
    categories => { categories[1].examples[0].value = "bad\nvalue"; },
    categories => { categories[1].examples[0].value = "untrusted.com"; },
    categories => { categories[1].examples[0].value = "A".repeat(41); },
    categories => { categories[1].examples[0].label = "B".repeat(25); },
    categories => { categories[1].examples[0].label = "Username"; },
  ]) {
    response = structuredClone(valid);
    mutate(response.categories);
    await f.client.showGuide();
    assert.equal(f.state().importPlan.guide.phase, "error");
    assert.equal(f.state().importPlan.guide.data, undefined);
    f.client.backToPreview();
  }
  response = late.promise;
  const pending = f.client.showGuide();
  await settled();
  f.revoke("timeout");
  late.resolve(valid);
  await pending;
  assert.equal(f.state().importPlan, undefined);
});

test("only the selected source and an available ordinal can be confirmed", async () => {
  for (const source of ["one_password", "bitwarden"]) {
    const plan = importPlan({ source });
    plan.rows[4].imported = true;
    const sent = [];
    const f = await fixture({
      demo_import_preview: () => plan,
      demo_import_note: args => { sent.push({ ...args }); return ["session-note-" + "a".repeat(32)]; },
    }, true);
    await f.started;
    await f.client.unlock();
    await f.client.previewImport(source);
    for (const ordinal of [undefined, null, "6", 0, 3, 4, 5, 8, "7", NaN, source === "one_password" ? 2 : 1]) {
      await f.client.confirmImport([6, ordinal]);
    }
    for (const invalid of [[], 6, null, [6, 6], [7, 7], [1, 2, 5, 6, 7], new Array(2)]) {
      await f.client.confirmImport(invalid);
    }
    assert.deepEqual(sent, []);
    await f.client.confirmImport([6]);
    assert.deepEqual(sent, [{ session: "synthetic-session", source, preview: plan.preview, ordinals: [6], keepBoth: [] }]);
    assert.equal(f.state().importPlan.phase, "unconfirmed");
    await f.client.confirmImport([6]);
    assert.equal(sent.length, 1);
  }
});

test("only exact per-row title consent can authorize a batch, including after a stale reply", async () => {
  const plan = importPlan();
  plan.rows[4].collision = plan.rows[6].collision = true;
  const sent = [];
  const pending = deferred();
  const f = await fixture({
    demo_import_preview: () => plan,
    demo_import_note: args => { sent.push({ ...args }); return pending.promise; },
  }, true);
  await f.started;
  await f.client.unlock();
  await f.client.previewImport("one_password");
  for (const consent of [undefined, [], null, 5, [5], [7], [5, 5], [5, 6], [5, 7, 6], ["5", 7]]) {
    await f.client.confirmImport([5, 6, 7], consent);
  }
  await f.client.confirmImport([6], [5]);
  assert.deepEqual(sent, []);
  const old = f.client.confirmImport([5, 6, 7], [5, 7]);
  await settled();
  assert.deepEqual(sent, [{ session: "synthetic-session", source: "one_password", preview: plan.preview,
    ordinals: [5, 6, 7], keepBoth: [5, 7] }]);
  f.revoke();
  await f.client.unlock();
  await f.client.previewImport("one_password");
  pending.resolve(["a", "b", "c"].map(letter => "session-record-" + letter.repeat(32)));
  await old;
  await f.client.confirmImport([5, 6, 7]);
  assert.equal(sent.length, 1);
  assert.equal(f.state().importPlan.phase, "ready");
  assert.equal(f.state().selected, null);
});

test("batch confirmation rejects partial, duplicate, malformed and reordered ID replies", async () => {
  const note = "session-note-" + "a".repeat(32);
  const record = "session-record-" + "b".repeat(32);
  const other = "session-record-" + "c".repeat(32);
  for (const response of [note, [], [note], [note, record, record], [note, record, "bad"], [record, note, other]]) {
    const f = await fixture({ demo_import_preview: importPlan, demo_import_note: () => response }, true);
    await f.started;
    await f.client.unlock();
    await f.client.previewImport("one_password");
    await f.client.confirmImport([1, 5, 7]);
    assert.equal(f.state().importPlan.phase, "unconfirmed");
    assert.equal(f.commands.some(c => c.command === "demo_select"), false);
  }
});

test("replacing a source invalidates delayed decisions before confirmation", async () => {
  const delay = deferred();
  const f = await fixture({
    demo_import_preview: args => args.source === "bitwarden" ? importPlan(args) : delay.promise,
  }, true);
  await f.started;
  await f.client.unlock();
  const old = f.client.previewImport("one_password");
  await settled();
  const fresh = f.client.previewImport("bitwarden");
  await f.client.confirmImport([5]);
  delay.resolve(importPlan());
  await Promise.all([old, fresh]);
  await f.client.confirmImport([1]);
  assert.equal(f.state().importPlan.source, "bitwarden");
  assert.equal(f.state().importPlan.phase, "ready");
  assert.equal(f.commands.some(c => c.command === "demo_import_note"), false);
});

test("password suggestions stay out of view state and require explicit use in an offline Login", async () => {
  const settings = { mode: "password", length: 24, digits: true, symbols: true };
  const good = "Ab2!".padEnd(24, "x");
  const used = [];
  const sent = [];
  let active = false;
  let phase;
  let reply;
  const f = await fixture({
    demo_generate_password(fields) { sent.push({ ...fields }); return reply; },
  }, false, {
    allowNotes: true, generatorActive: () => active, generatorStatus: value => { phase = value; },
    replaceDraftPassword: value => used.push(value),
  });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.generate(settings);
  f.client.beginNote();
  await f.client.generate(settings);
  active = true;
  for (const options of [{ ...settings, length: 15 }, { ...settings, length: 65 }, { ...settings, digits: 1 },
    { mode: "passphrase", words: 9 }, { mode: "passphrase", words: 13 }]) await f.client.generate(options);
  assert.deepEqual(sent, []);
  for (reply of [null, {}, "a".repeat(24), good + "x", good.replace("!", "<"), good.replace("2", "B"),
    Promise.resolve("bad")]) {
    await f.client.generate(settings);
    assert.equal(phase, "error");
    f.client.useGenerated();
    assert.deepEqual(used, []);
  }
  reply = good;
  await f.client.generate({ ...settings, title: "private" });
  assert.deepEqual(sent.at(-1), { session: "synthetic-session", ...settings });
  assert.equal(phase, "ready");
  assert.equal(JSON.stringify(f.state()).includes(good), false);
  assert.deepEqual(used, []);
  f.client.useGenerated();
  f.client.useGenerated();
  assert.deepEqual(used, [good]);
  const phrase = { mode: "passphrase", words: 12 };
  await f.client.generate(phrase);
  assert.equal(phase, "error");
  reply = Array(12).fill("tree").join("-");
  await f.client.generate(phrase);
  assert.deepEqual(sent.at(-1), { session: "synthetic-session", ...phrase });
  f.client.useGenerated();
  assert.deepEqual(used, [good, reply]);
});

test("late generator replies cannot cross regeneration, discard, cancel, save or lock", async () => {
  const settings = { mode: "password", length: 16, digits: false, symbols: false };
  for (const action of ["regenerate", "discard", "cancel", "save", "lock"]) {
    const late = deferred();
    const used = [];
    let response = late.promise;
    const f = await fixture({ demo_generate_password: () => response }, false, {
      allowNotes: true, generatorActive: () => true, generatorStatus() {}, readDraft: () => null,
      replaceDraftPassword: value => used.push(value),
    });
    await f.started;
    await f.client.unlock();
    await settled();
    f.client.beginNote();
    const pending = f.client.generate(settings);
    response = "A".padEnd(16, "b");
    if (action === "regenerate") await f.client.generate(settings);
    if (action === "discard") f.client.discardGenerated();
    if (action === "save") await f.client.saveNote();
    if (action === "cancel") { f.client.cancelNote(); f.client.beginNote(); }
    if (action === "lock") { f.revoke(); await f.client.unlock(); f.client.beginNote(); }
    assert.equal(f.commands.find(c => c.command === "demo_generate_password").fields.session, "");
    late.resolve("B".padEnd(16, "c"));
    await pending;
    f.client.useGenerated();
    assert.deepEqual(used, action === "regenerate" ? [response] : []);
  }
});

test("structured records require offline session IDs, bounded fields and exact ordered labels", async () => {
  const item = { id: "session-record-" + "a".repeat(32), kind: "sample_api_credential", title: "Example" };
  for (const [allowNotes, row] of [[false, item], [true, { ...item, id: "synthetic-login" }],
    [true, { ...item, kind: "sample_unknown" }], [true, { ...item, values: [] }]]) {
    const f = await fixture({ demo_search: () => [row] }, false, { allowNotes });
    await f.started;
    await f.client.unlock();
    await settled();
    assert.equal(f.state().search, "error");
  }
  const expected = ["Service", "Scope", "Token"].map(label => ({ label, value: " Fictional " }));
  let fields = expected;
  const f = await fixture({
    demo_search: () => [item],
    demo_reveal: () => ({ ...item, note: "", fields }),
  }, true, { allowNotes: true });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(item.id);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, expected);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, []);
  for (fields of [[], expected.slice().reverse(), [...expected, expected[0]],
    ...[" ", "é".repeat(65), "line\nbreak"].map(value => [...expected.slice(0, 2), { label: "Token", value }]),
    [...expected.slice(0, 2), { ...expected[2], extra: true }]]) {
    await f.client.select(item.id);
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "error");
    assert.deepEqual(f.state().fields, []);
  }
});

test("structured edit replies clear their nested values after invalid data or late delivery", async () => {
  const item = { id: "session-record-" + "a".repeat(32), kind: "sample_bank_account", title: "Practice" };
  for (const values of [["Example", "0000"], ["Example", "0000", " "], ["Example", "0000", "1111"]]) {
    const late = values.at(-1) === "1111";
    const edit = deferred();
    let filled = false;
    const f = await fixture({ demo_search: () => [item], demo_begin_edit: () => edit.promise }, false,
      { allowNotes: true, fillEdit: () => { filled = true; } });
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.select(item.id);
    const pending = f.client.beginEdit();
    await settled();
    if (late) f.revoke();
    edit.resolve({ title: item.title, kind: item.kind, revision: "c".repeat(32), record: { kind: item.kind, values } });
    await pending;
    assert.equal(filled, false);
    assert.equal(values.every(value => value === ""), true);
    assert.equal(late ? f.state().phase : f.state().composer, late ? "locked" : "error");
  }
});

test("type filter restricts only validated offline rows, preserves search and retry, resets on Quick Access", async () => {
  const live = await fixture();
  await live.started;
  await live.client.unlock();
  await settled();
  const before = live.commands.length;
  await live.client.filterByType("card");
  assert.equal(live.commands.length, before);
  assert.deepEqual(live.state().rows, notes);

  let rows = notes;
  const f = await fixture({ demo_search: () => rows }, false, { allowNotes: true });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.search("sample");
  const count = f.commands.length;
  for (const type of ["other", "__proto__", "constructor", ["card"]]) await f.client.filterByType(type);
  assert.equal(f.commands.length, count);
  await f.client.filterByType("card");
  assert.deepEqual(f.commands.at(-1), { command: "demo_search", fields: { session: "synthetic-session", query: "sample" } });
  assert.deepEqual(f.state().rows, [notes[2]]);
  await f.client.select(notes[0].id);
  assert.equal(f.state().selected, null);
  rows = [...notes, { ...notes[0], kind: "unknown" }];
  await f.client.search("test");
  assert.equal(f.state().search, "error");
  rows = notes;
  await f.client.retrySearch();
  assert.equal(f.state().query, "test");
  assert.deepEqual(f.state().rows, [notes[2]]);
  f.client.beginNote();
  await f.client.filterByType("identity");
  f.client.cancelNote();
  assert.equal(f.state().filter, "card");
  f.client.quickAccess();
  await settled();
  assert.equal(f.state().filter, "");
  assert.equal(f.state().query, "");
  assert.deepEqual(f.state().rows, notes);
});

test("type filter drops late reveal and stale results, then clears on lock", async () => {
  const reveal = deferred();
  const search = deferred();
  let delay = false;
  const f = await fixture({ demo_reveal: () => reveal.promise, demo_search: () => delay ? search.promise : notes },
    false, { allowNotes: true });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select(notes[0].id);
  const late = f.client.toggleReveal();
  delay = true;
  const pending = f.client.filterByType("card");
  await settled();
  assert.equal(f.state().selected, null);
  assert.deepEqual(f.state().rows, []);
  delay = false;
  const latest = f.client.filterByType("secure_note");
  search.resolve([notes[2]]);
  reveal.resolve({ ...notes[0], note: "private", fields: [] });
  await Promise.all([late, pending, latest]);
  assert.deepEqual(f.state().rows, notes.slice(0, 2));
  assert.equal(f.state().note, "");
  assert.equal(f.state().reveal, "hidden");
  f.revoke();
  assert.equal(f.state().filter, "");
  assert.deepEqual(f.state().rows, []);
});

test("receipt tracks only verified outcomes, clears on uncertain writes and never contains item data", async () => {
  const card = { id: "session-record-" + "a".repeat(32), title: "Private", kind: "card" };
  const identity = { ...card, id: "session-record-" + "b".repeat(32), kind: "identity" };
  const plan = importPlan();
  plan.rows[0].imported = true;
  let response = [identity.id, card.id];
  let rows = [];
  const f = await fixture({
    demo_search: () => rows,
    demo_import_preview: () => plan,
    demo_import_note: () => { rows = [card, identity]; return response; },
  }, true, { focusCreated() {} });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.previewImport("one_password");
  await f.client.confirmImport([6, 5]);
  assert.equal(f.state().selected.id, identity.id);
  assert.equal(f.state().reveal, "hidden");
  const receipt = f.state().receipt;
  assert.deepEqual(receipt.rows.map(row => row.outcome), ["earlier", "blocked", "blocked", "blocked", "added", "added", "skipped"]);
  assert.doesNotMatch(JSON.stringify(receipt), /Private|session-|a{32}|b{32}|preview|collision/);
  const before = f.commands.length;
  f.client.reviewImport();
  f.client.closeImport();
  assert.equal(f.commands.length, before);
  assert.equal(f.state().selected.id, identity.id);
  await f.client.previewImport("one_password");
  response = [];
  await f.client.confirmImport([7]);
  assert.equal(f.state().importPlan.phase, "unconfirmed");
  assert.equal(f.state().receipt, undefined);
});

test("no receipt for missing, reused, swapped or revoked refreshed records", async () => {
  const card = { id: "session-record-" + "c".repeat(32), title: "Private", kind: "card" };
  const login = { ...card, id: "session-record-" + "d".repeat(32), kind: "sample_login" };
  for (const mode of ["missing", "reused", "swapped", "locked"]) {
    const refresh = deferred();
    let confirmed = false;
    const f = await fixture({
      demo_search: () => confirmed ? refresh.promise : mode === "reused" ? [card] : [],
      demo_import_preview: importPlan,
      demo_import_note: () => { confirmed = true; return mode === "swapped" ? [login.id, card.id] : [card.id, login.id]; },
    }, true);
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.previewImport("one_password");
    const pending = f.client.confirmImport([5, 7]);
    await settled();
    if (mode === "locked") f.revoke();
    refresh.resolve(mode === "missing" ? [card] : [card, login]);
    await pending;
    assert.equal(f.state().receipt, undefined);
    assert.equal(f.commands.some(c => c.command === "demo_select"), false);
  }
});

test("receipt disappears on edits, removals and lock during review", async () => {
  for (const operation of ["edit", "remove", "lock"]) {
    const note = { id: "session-note-" + "d".repeat(32), title: "Example", kind: "secure_note" };
    let saved = false;
    const write = deferred();
    const f = await fixture({
      demo_search: () => saved ? [note] : [],
      demo_import_preview: importPlan,
      demo_import_note: () => { saved = true; return [note.id]; },
      demo_begin_edit: () => ({ title: note.title, kind: note.kind, revision: "e".repeat(32), note: "Text" }),
      demo_update_item: () => write.promise,
      demo_delete_item: () => write.promise,
    }, true, {
      allowNotes: true, focusCreated() {}, fillEdit() {},
      readDraft: () => ({ title: note.title, note: "Revised" }),
    });
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.previewImport("one_password");
    await f.client.confirmImport([1]);
    assert.equal(f.state().receipt.source, "one_password");
    if (operation === "lock") {
      f.client.reviewImport();
      f.revoke();
      assert.equal(f.state().importPlan, undefined);
      assert.equal(f.state().receipt, undefined);
      continue;
    }
    await f.client.beginEdit();
    if (operation === "remove") f.client.requestRemoval(true);
    const pending = operation === "remove" ? f.client.removeItem() : f.client.saveNote();
    await settled();
    assert.equal(f.state().receipt, undefined);
    write.resolve(operation === "remove" ? null : note.id);
    await pending;
    assert.equal(f.state().receipt, undefined);
  }
});

test("local empty records reveal successfully while failures and stale requests stay masked", async () => {
  for (const kind of ["card", "identity"]) {
    const row = { id: kind, title: "Local " + kind, kind };
    const pending = deferred();
    const empty = { ...row, note: "", fields: [] };
    const replies = [null, empty, pending.promise];
    const f = await fixture({
      demo_search: () => [row], demo_reveal: () => replies.shift(),
    }, false, { takePassword: () => new Uint8Array([1]) });
    await f.started;
    await f.client.unlock();
    await settled();
    await f.client.select(kind);
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "error");
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "visible");
    assert.deepEqual(f.state().fields, []);
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "hidden");
    const late = f.client.toggleReveal();
    f.revoke("timeout");
    pending.resolve(empty);
    await late;
    assert.equal(f.state().phase, "locked");
    assert.equal(f.state().reveal, "hidden");
    assert.deepEqual(f.state().fields, []);
  }
});

test("Quick Access starts fresh and returns to the chosen duplicate with late secrets masked", async () => {
  const late = deferred();
  const f = await fixture({ demo_reveal: () => late.promise }, false, { allowNotes: true });
  await f.started;
  await f.client.unlock();
  await f.client.search("north", "secure_note");
  f.client.quickAccess();
  await settled();
  assert.equal(f.state().quick, true);
  assert.equal(f.state().query, "");
  assert.equal(f.state().selected, null);
  await f.client.select(notes[1].id);
  const pending = f.client.toggleReveal();
  const calls = f.commands.length;
  f.client.viewVault();
  assert.equal(f.state().quick, false);
  assert.equal(f.state().selected.id, notes[1].id);
  assert.equal(f.commands.length, calls);
  late.resolve({ ...notes[1], note: "private", fields: [] });
  await pending;
  assert.equal(f.state().reveal, "hidden");
  assert.equal(f.state().note, "");
  f.client.quickAccess();
  await f.client.lock();
  await settled();
  assert.equal(f.state().quick, false);
  assert.deepEqual(f.state().rows, []);
});

test("opening preferences conceals a revealed note and keeps the search and identity", async () => {
  const f = await fixture();
  await f.started;
  await f.client.unlock();
  await f.client.search("Shared");
  await f.client.select(notes[0].id);
  await f.client.toggleReveal();
  assert.equal(f.state().reveal, "visible");
  f.client.conceal();
  assert.equal(f.state().query, "Shared");
  assert.equal(f.state().selected.id, notes[0].id);
  assert.equal(f.state().note, "");
  assert.equal(f.state().reveal, "hidden");
});

test("Quick Access respects settings, drafts and lock, and All items resets both filters", async () => {
  let settings = true;
  const f = await fixture({}, false, {
    allowNotes: true, preferencesOpen: () => settings, closePreferences() { settings = false; },
  });
  await f.started;
  f.client.quickAccess();
  assert.equal(f.commands.length, 0);
  await f.client.unlock();
  await settled();
  await f.client.filterByType("card");
  await f.client.search("card");
  settings = true;
  const count = f.commands.length;
  f.client.quickAccess();
  await settled();
  assert.equal(f.commands.length, count);
  settings = false;
  f.client.beginNote();
  f.client.quickAccess();
  f.client.browseAll();
  assert.equal(f.state().composer, "editing");
  assert.equal(f.state().filter, "card");
  assert.equal(f.state().query, "card");
  f.client.cancelNote();
  f.client.browseAll();
  await settled();
  assert.equal(f.state().filter, "");
  assert.equal(f.state().query, "");
  assert.deepEqual(f.state().rows, notes);
  settings = true;
  f.revoke("timeout");
  assert.equal(settings, false);
  assert.equal(f.state().phase, "locked");
});

test("fictional archive refuses malformed plans, bulk selection and missing consent; close cancels only its nonce", async () => {
  const note = { kind: "secure_note", mapping: "secure_note", imported: false, collision: false, omissions: [] };
  const plan = { preview: "d".repeat(32), rows: [
    { ...note, ordinal: 1 }, { ...note, ordinal: 2 },
    { ...note, ordinal: 3, mapping: "review", omissions: ["inactive"] },
    { ...note, ordinal: 4, kind: "login", mapping: "login" },
    { ...note, ordinal: 5, kind: "login", mapping: "review", omissions: ["history"] },
  ] };
  let preview = plan;
  const decisions = [];
  const f = await fixture({
    demo_import_preview: () => preview,
    demo_import_note: fields => { decisions.push({ ...fields }); return []; },
  }, true);
  await f.started;
  await f.client.unlock();
  await settled();
  for (const invalid of [importPlan(),
    { ...plan, rows: plan.rows.map(row => row.ordinal === 3 ? { ...note, ordinal: 3 } : row) },
    { ...plan, rows: plan.rows.map(row => row.ordinal === 5 ? { ...row, mapping: "login", omissions: [] } : row) },
    { ...plan, rows: plan.rows.map(row => row.ordinal === 4 ? { ...row, omissions: ["history"] } : row) },
  ]) {
    preview = invalid;
    await f.client.previewImport("archive");
    assert.equal(f.state().importPlan.phase, "error");
  }
  preview = plan;
  await f.client.previewImport("archive");
  await f.client.confirmImport([1, 2]);
  await f.client.confirmImport([4, 1]);
  await f.client.confirmImport([5]);
  await f.client.confirmImport([3]);
  assert.equal(decisions.length, 0);
  f.client.closeImport();
  assert.deepEqual(decisions, [{ source: "archive", preview: plan.preview, session: "synthetic-session", ordinals: [], keepBoth: [] }]);
  plan.rows[0].collision = true;
  await f.client.previewImport("archive");
  await f.client.confirmImport([1]);
  assert.equal(decisions.length, 1);
  await f.client.lock();
  assert.equal(f.state().importPlan, undefined);
});

test("synced Logins require local mode, a current selection and an exact explicit reveal", async () => {
  const one = { id: "one", kind: "synced_login", title: "Duplicate" };
  const two = { ...one, id: "two" };
  const unsupported = { ...one, id: "three", kind: "login" };
  const fields = ["Website", "Username", "Password"].map(label => ({ label, value: "mock-" + label }));
  const detail = { ...one, note: "", fields };
  let result = detail;
  let rows = [one, two, unsupported];
  const api = { demo_search: () => rows, demo_reveal: () => result };
  const sample = await fixture(api, false, { allowNotes: true });
  await sample.started;
  await sample.client.unlock();
  await settled();
  assert.equal(sample.state().search, "error");
  const f = await fixture(api, false, { takePassword: () => new Uint8Array([1]) });
  await f.started;
  await f.client.unlock();
  await settled();
  await f.client.select("three");
  await f.client.toggleReveal();
  await f.client.select("one");
  await f.client.beginEdit();
  await f.client.toggleOtp();
  assert.deepEqual(f.state().fields, []);
  assert.ok(f.commands.every(({ command }) => ["demo_unlock", "demo_select", "demo_search"].includes(command)));
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, fields);
  await f.client.toggleReveal();
  assert.deepEqual(f.state().fields, []);
  for (result of [{ ...detail, id: "two" }, { ...detail, kind: "sample_login" }, { ...detail, fields: fields.slice(1) },
    { ...detail, fields: [...fields].reverse() }, { ...detail, extra: true },
    ...["", " ", "a\nb", "a\u2028b", "é".repeat(257)].map(value =>
      ({ ...detail, fields: [fields[0], fields[1], { label: "Password", value }] }))]) {
    await f.client.toggleReveal();
    assert.equal(f.state().reveal, "error");
    assert.deepEqual(f.state().fields, []);
  }
  for (const action of ["select", "lock"]) {
    const late = deferred();
    result = late.promise;
    await f.client.select("one");
    const pending = f.client.toggleReveal();
    if (action === "select") await f.client.select("two");
    else f.revoke();
    late.resolve(detail);
    await pending;
    assert.deepEqual(f.state().fields, []);
  }
  rows = [{ ...one, username: "forbidden" }];
  await f.client.unlock();
  await settled();
  assert.equal(f.state().search, "error");
  assert.deepEqual(f.state().rows, []);
});
