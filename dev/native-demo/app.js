const commonKinds = Object.freeze({ secure_note: "Secure note", card: "Card", identity: "Identity" });
const structured = Object.freeze({
  sample_document: { name: "Document", labels: ["Format", "Description"],
    hint: "Metadata only. Describe a fictional document. No files can be attached." },
  sample_api_credential: { name: "API Credential", labels: ["Service", "Scope", "Token"], masked: [2] },
  sample_bank_account: { name: "Bank Account", labels: ["Institution", "Account number", "Routing number"], masked: [1, 2] },
  sample_crypto_wallet: { name: "Crypto Wallet", labels: ["Wallet", "Network"],
    hint: "Metadata only. Use a fictional wallet name. Never enter a seed phrase or private key." },
  sample_database: { name: "Database", labels: ["Host", "Username", "Password"], masked: [2] },
  sample_driver_license: { name: "Driver License", labels: ["Holder", "Region", "License number"], masked: [2] },
  sample_email_account: { name: "Email Account", labels: ["Address", "Incoming server", "Outgoing server"] },
  sample_medical_record: { name: "Medical Record", labels: ["Provider", "Record type"],
    hint: "Metadata only. Invent a provider and record type. Leave out clinical data." },
  sample_membership: { name: "Membership", labels: ["Organization", "Level", "Member ID"], masked: [2] },
  sample_outdoor_license: { name: "Outdoor License", labels: ["Permit type", "Region", "Permit number"], masked: [2] },
  sample_passport: { name: "Passport", labels: ["Holder", "Issuing country", "Passport number"], masked: [2] },
  sample_reward_program: { name: "Reward Program", labels: ["Program", "Tier", "Member ID"], masked: [2] },
  sample_ssh_key: { name: "SSH Key", labels: ["Purpose", "Host"],
    hint: "Metadata only. Describe a fictional use and host. Never enter key material." },
  sample_server: { name: "Server", labels: ["Host", "Username", "Password"], masked: [2] },
  sample_social_security_number: { name: "Social Security Number", labels: ["Name", "Issuing agency", "Identifier"], masked: [2] },
  sample_software_license: { name: "Software License", labels: ["Product", "Edition", "License key"], masked: [2] },
  sample_wireless_router: { name: "Wireless Router", labels: ["Network", "Network password", "Admin password"], masked: [1, 2] },
});
const isStructured = kind => Object.hasOwn(structured, kind);
const kinds = Object.freeze({
  ...commonKinds, sample_login: "Login", sample_password: "Password",
  ...Object.fromEntries(Object.entries(structured).map(([kind, type]) => [kind, type.name])),
});
const wakeGapMs = 2500;
const otpPeriodMs = 30000;
const hasPassword = kind => kind === "sample_login" || kind === "sample_password";
const builtInLogin = row => row?.kind === "sample_login" && row.id === "synthetic-login";
const emptyState = () => ({
  phase: "locked", quick: false, query: "", filter: "", rows: [], search: "idle", selected: null,
  detail: "idle", reveal: "hidden", note: "", fields: [], notice: "",
});

const localLogins = Object.freeze({ synced_login: "Synced Login", login: "Login (unavailable)" });
function validRows(rows, offline, local) {
  return Array.isArray(rows) && rows.length <= 32 && rows.every(row =>
    row && typeof row.id === "string" && /^[A-Za-z0-9_-]{1,128}$/.test(row.id) &&
    typeof row.title === "string" && row.title.length <= 4096 && typeof row.kind === "string" &&
    (Object.hasOwn(localLogins, row.kind) ? local && !offline && Object.keys(row).length === 3 :
      Object.hasOwn(kinds, row.kind) && (Object.hasOwn(commonKinds, row.kind) ||
        (offline && (builtInLogin(row) || editable(row)) && Object.keys(row).length === 3)))
  ) && new Set(rows.map(row => row.id)).size === rows.length;
}

function validField(field) {
  return field && typeof field.label === "string" && field.label.trim() && field.label.length <= 64 &&
    typeof field.value === "string" && field.value.length > 0 && field.value.length <= 512 &&
    new TextEncoder().encode(field.value).length <= 512 && !/\p{Cc}/u.test(field.label + field.value);
}

const importKinds = { ...commonKinds, login: "Login", other: "Other" };
const omissions = {
  credentials: "credentials", custom_fields: "custom fields", history: "history",
  files: "files", inactive: "inactive item", unsupported_type: "unsupported type",
};

const blockedLogin = {
  one_password: {
    ordinal: 2, omissions: ["credentials", "history", "hotp", "passkey"],
    warning: "Counter-based codes (HOTP) and passkeys won’t transfer.",
    action: "Keep the original authenticator. Check the service’s instructions first. Generating a code can advance the counter.",
  },
  bitwarden: {
    ordinal: 1, omissions: ["credentials", "totp", "passkey"],
    warning: "Time-based codes (TOTP) and passkeys won’t transfer.",
    action: "Keep the original authenticator until you set up and verify codes again with the service.",
  },
};

const guideFields = {
  display: "Viewing", creation: "Creating", preservation: "What carries over",
  backend: "Destination requirements", action: "Next step",
};

function validGuide(data) {
  function exampleText(text, limit) {
    return typeof text === "string" && text.length <= limit && text.trim() === text &&
      /^[A-Za-z .@-]+$/.test(text) && (!/[.@]/.test(text) || /[.@]example\.invalid$/.test(text));
  }
  function validExamples(row) {
    const fields = row.examples;
    if (!Array.isArray(fields)) return false;
    if (row.label === "Unknown category") return fields.length === 0;
    return fields.length >= 3 && fields.length <= 4 &&
      fields.every(field => field && Object.keys(field).length === 2 &&
        exampleText(field.label, 24) && exampleText(field.value, 40)) &&
      new Set(fields.map(field => field.label)).size === fields.length;
  }
  function validRows(rows, length, keys, categories = false) {
    return Array.isArray(rows) && rows.length === length &&
      rows.every(row => row && Object.keys(row).length === keys.length + (categories ? 1 : 0) &&
        keys.every(key => Object.hasOwn(row, key) && typeof row[key] === "string" &&
          row[key].trim() && row[key].length <= 512 && !/\p{Cc}/u.test(row[key])) &&
        (!categories || validExamples(row))) &&
      new Set(rows.map(row => row.label)).size === length;
  }
  return data && Object.keys(data).length === 2 &&
    validRows(data.categories, 24, ["label", ...Object.keys(guideFields)], true) &&
    data.categories[22].label === "Custom category" && data.categories[23].label === "Unknown category" &&
    validRows(data.checks, 6, ["label", "action"]);
}

function selectable(row) {
  return row && !row.imported && row.kind === row.mapping && (Object.hasOwn(commonKinds, row.kind) || row.kind === "login") &&
    row.omissions.length === 0;
}

const outcomeLabels = { added: "Added now", earlier: "Added earlier this session", skipped: "Not selected", blocked: "Blocked" };

function importReceipt(plan, selected) {
  const rows = plan.rows.map(row => ({
    ordinal: row.ordinal, kind: row.kind, omissions: [...row.omissions],
    outcome: selected.includes(row) ? "added" : row.imported ? "earlier" : selectable(row) ? "skipped" : "blocked",
  }));
  return { source: plan.source, rows };
}

function validPreview(plan, source) {
  if (!plan || Object.keys(plan).length !== 2 || typeof plan.preview !== "string" ||
      !Array.isArray(plan.rows)) return false;
  if (source === "archive") {
    if (plan.rows.length !== 5 || !plan.rows.every((row, index) => {
      const kind = index < 3 ? "secure_note" : "login";
      const blocked = index === 2 ? "inactive" : index === 4 ? "history" : null;
      return row && Object.keys(row).length === 6 && row.ordinal === index + 1 && row.kind === kind &&
        typeof row.imported === "boolean" && typeof row.collision === "boolean" && Array.isArray(row.omissions) &&
        (blocked ? !row.imported && !row.collision && row.mapping === "review" &&
          row.omissions.length === 1 && row.omissions[0] === blocked :
          row.mapping === kind && !row.omissions.length && !(row.imported && row.collision));
    })) return false;
    return plan.rows.some(selectable) ? /^[a-f0-9]{32}$/.test(plan.preview) : plan.preview === "";
  }
  if (plan.rows.length !== 7) return false;
  // Only these fixed source ordinals are eligible. A review row cannot be
  // promoted by a mismatched or malformed preview.
  const noteOrdinal = source === "one_password" ? 1 : 2;
  const blocked = blockedLogin[source];
  for (const [index, row] of plan.rows.entries()) {
    if (!row || Object.keys(row).length !== 6 || typeof row.collision !== "boolean" || row.ordinal !== index + 1 ||
        typeof row.imported !== "boolean" || typeof row.kind !== "string" || !Object.hasOwn(importKinds, row.kind) ||
        !Array.isArray(row.omissions) || row.omissions.length > 6) return false;
    if (row.ordinal === blocked.ordinal) {
      if (row.kind !== "login" || row.mapping !== "review" || row.imported || row.collision ||
          row.omissions.length !== blocked.omissions.length ||
          !blocked.omissions.every((code, i) => row.omissions[i] === code)) return false;
      continue;
    }
    if ((row.kind === "login" && row.ordinal !== 7) ||
        !row.omissions.every(code => typeof code === "string" && Object.hasOwn(omissions, code)) ||
        new Set(row.omissions).size !== row.omissions.length) return false;
    if (row.collision && !selectable(row)) return false;
    const expected = row.ordinal === noteOrdinal ? "secure_note" :
      row.ordinal === 5 ? "card" : row.ordinal === 6 ? "identity" : row.ordinal === 7 ? "login" : null;
    if (expected) {
      if (row.kind !== expected || row.mapping !== expected || row.omissions.length) return false;
    } else if (row.imported || !row.omissions.length || row.mapping !==
      (["login", "secure_note"].includes(row.kind) ? "review" : "unsupported")) return false;
  }
  return plan.rows.some(selectable) ? /^[a-f0-9]{32}$/.test(plan.preview) : plan.preview === "";
}

function foldedTitle(value) {
  return value.trim().replace(/[A-Z]/g, letter => letter.toLowerCase());
}

function editable(row) {
  return row && (row.kind === "secure_note" ? /^session-note-[0-9a-f]{32}$/ :
    /^session-record-[0-9a-f]{32}$/).test(row.id);
}

const recordKeys = {
  card: ["holder", "digits", "month", "year"],
  identity: ["first", "last", "alias"],
  sample_login: ["website", "username", "password"],
  sample_password: ["password"],
};
const siteName = /^[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?$/;
const userName = /^[a-zA-Z0-9._-]{1,32}$/;
const validShortText = text => text.trim() && new TextEncoder().encode(text).length <= 128 && !/\p{Cc}/u.test(text);

function validEdit(row, draft) {
  if (!draft || Object.keys(draft).length !== 4 || draft.title !== row.title ||
      draft.kind !== row.kind || typeof draft.revision !== "string" || !/^[a-f0-9]{32}$/.test(draft.revision)) return false;
  if (row.kind === "secure_note") return typeof draft.note === "string" && draft.note.length <= 8192;
  if (isStructured(row.kind)) {
    const record = draft.record;
    return record?.kind === row.kind && Object.keys(record).length === 2 &&
      Array.isArray(record.values) && record.values.length === structured[row.kind].labels.length &&
      record.values.every(value => typeof value === "string" && validShortText(value));
  }
  const keys = recordKeys[row.kind];
  return draft.record?.kind === row.kind && Object.keys(draft.record).length === keys.length + 1 &&
    keys.every(key => typeof draft.record[key] === "string" && draft.record[key].length <= 128) &&
    (!hasPassword(row.kind) || validShortText(draft.record.password)) &&
    (row.kind !== "sample_login" || (siteName.test(draft.record.website) && userName.test(draft.record.username)));
}

function clearDraft(draft) {
  if (!draft) return;
  draft.title = draft.session = "";
  if (draft.revision) draft.revision = "";
  if (draft.record) {
    if (Array.isArray(draft.record.values)) draft.record.values.fill("");
    for (const key of Object.keys(draft.record)) draft.record[key] = "";
  } else draft.note = "";
}

function validGeneration(options) {
  if (options?.mode === "passphrase") return Number.isInteger(options.words) && options.words >= 10 && options.words <= 12;
  return options?.mode === "password" && Number.isInteger(options.length) && options.length >= 16 && options.length <= 64 &&
    typeof options.digits === "boolean" && typeof options.symbols === "boolean";
}

function validGenerated(value, options) {
  if (typeof value !== "string" || value.length > 128) return false;
  if (options.mode === "passphrase") {
    const words = value.split("-");
    return words.length === options.words && words.every(word => /^[a-z]{3,8}$/.test(word));
  }
  return value.length === options.length && /^[A-Za-z0-9!@#$%*_+=?-]+$/.test(value) &&
    /[A-Z]/.test(value) && /[a-z]/.test(value) &&
    /[0-9]/.test(value) === options.digits && /[!@#$%*_+=?-]/.test(value) === options.symbols;
}

export function createDemoSession(bridge, view, now = Date.now) {
  let state = emptyState();
  let session = null;
  let pendingDraft;
  let revision;
  let previewToken;
  let pendingImport;
  let pendingPassword;
  let generation = 0;
  let pendingGeneration;
  let candidate;
  function discardGenerated(close = true) {
    generation++;
    if (pendingGeneration) pendingGeneration.session = "";
    pendingGeneration = undefined;
    candidate = undefined;
    view.generatorStatus?.(close ? "closed" : "idle");
  }
  function generatingCredential() {
    return view.allowNotes && state.phase === "open" && state.composer === "editing" &&
      (!state.selected || hasPassword(state.selected.kind)) && view.generatorActive?.();
  }
  async function generate(options) {
    if (!pulse() || !generatingCredential()) return;
    discardGenerated(false);
    if (!validGeneration(options)) return;
    const request = generation;
    const fields = options.mode === "passphrase" ? { session, mode: options.mode, words: options.words } :
      { session, mode: options.mode, length: options.length, digits: options.digits, symbols: options.symbols };
    pendingGeneration = fields;
    view.generatorStatus("pending");
    let value;
    try {
      value = await bridge.invoke("demo_generate_password", fields);
    } catch {
      // Only fixed status text reaches the editor.
    } finally {
      fields.session = "";
      if (pendingGeneration === fields) pendingGeneration = undefined;
    }
    if (request !== generation || !pulse() || !generatingCredential()) return;
    if (validGenerated(value, fields)) candidate = value;
    view.generatorStatus(candidate ? "ready" : "error");
  }
  function useGenerated() {
    if (!pulse() || !candidate || !generatingCredential()) return;
    view.replaceDraftPassword(candidate);
    discardGenerated();
    view.focus("draft-password");
  }
  function clearPassword() {
    view.clearPassword?.();
    pendingPassword?.fill(0);
    pendingPassword = undefined;
  }
  let epoch = 0;
  let searchVersion = 0;
  let selectionVersion = 0;
  let revealVersion = 0;
  let otpVersion = 0;
  let cancelExpiry;

  function clearOtp(phase) {
    otpVersion++;
    cancelExpiry?.();
    cancelExpiry = undefined;
    state.otp = phase ? { phase } : undefined;
  }
  let navigationQueue = Promise.resolve();
  let connected = false;
  let connecting = true;
  let locking = false;
  let lastActivity = now();
  const render = () => view.render(state, { connected, connecting, locking });

  const clearSelection = () => {
    clearOtp();
    selectionVersion++;
    revealVersion++;
    state.selected = null;
    state.detail = "idle";
    state.reveal = "hidden";
    state.note = "";
    state.fields = [];
  };

  async function lock(message = "", notifyNative = true) {
    view.closePreferences?.();
    clearOtp();
    clearPassword();
    discardGenerated();
    revision = undefined;
    clearDraft(pendingDraft);
    pendingDraft = undefined;
    previewToken = undefined;
    if (pendingImport) pendingImport.preview = pendingImport.session = "";
    pendingImport = undefined;
    if (state.phase === "locked") return;
    const sendLock = notifyNative && connected;
    if (sendLock) locking = true;
    epoch++;
    session = null;
    navigationQueue = Promise.resolve();
    state = { ...emptyState(), notice: message };
    render();
    view.focus("unlock");
    if (sendLock) {
      try {
        await bridge.invoke("demo_lock", { session: null });
      } catch {
        connected = false;
        state.notice = "Native lock could not be confirmed. Close and reopen this window.";
      } finally {
        locking = false;
        render();
        view.focus("unlock");
      }
    }
  }

  function pulse() {
    const current = now();
    const elapsed = current - lastActivity;
    lastActivity = current;
    if (!Number.isSafeInteger(current) || elapsed < 0 || elapsed >= wakeGapMs) {
      void lock("The vault locked after the window paused.");
      return false;
    }
    if (state.otp?.phase === "visible") {
      const seconds = Math.ceil((state.otp.expires - current) / 1000);
      if (seconds <= 0) {
        clearOtp("expired");
        render();
      } else if (seconds !== state.otp.seconds) {
        state.otp.seconds = seconds;
        view.countdown?.(seconds);
      }
    }
    return true;
  }

  function navigate(command, fields, isCurrent) {
    // Search replaces the native visible IDs and clears the selection.
    // Run one mutation at a time and skip requests superseded in the queue.
    const next = navigationQueue.then(() => {
      if (isCurrent() && pulse()) return bridge.invoke(command, fields);
    });
    navigationQueue = next.catch(() => {});
    return next;
  }

  function conceal() {
    clearOtp();
    revealVersion++;
    state.note = "";
    state.fields = [];
    state.reveal = "hidden";
    render();
  }

  function viewVault() {
    if (!pulse() || state.phase !== "open" || !state.quick || state.composer || state.importPlan) return;
    state.quick = false;
    conceal();
    if (state.selected) view.focusCreated?.(state.selected.id);
    else view.focus("search");
  }

  function browseAll() {
    if (!pulse() || state.phase !== "open" || state.composer || state.importPlan) return;
    state.quick = false;
    void search("", "");
    view.focus("search");
  }

  function quickAccess() {
    if (view.preferencesOpen?.()) return;
    if (!pulse() || !connected || locking || state.composer || state.importPlan) return;
    if (state.phase === "open") {
      state.quick = true;
      void search("", "");
      view.focus("search");
    } else if (state.phase === "locked") {
      view.focus("unlock");
    }
  }

  async function start() {
    render();
    try {
      await bridge.listen("demo-locked", event => {
        const notice = event?.payload === "timeout"
          ? state.phase === "opening" ? "Sign-in timed out. Try again." : "Vault locked after inactivity."
          : "";
        void lock(notice, false);
      });
      if (view.nativeShortcut) await bridge.listen("quick-access", quickAccess);
      connected = true;
    } catch {
      state.notice = "The native demo connection is unavailable.";
    } finally {
      connecting = false;
      render();
      if (connected) view.focus("unlock");
    }
  }

  async function unlock() {
    if (!pulse() || !connected || locking || state.phase !== "locked") return;
    if (view.takePassword) {
      pendingPassword = view.takePassword();
      if (!pendingPassword.length || pendingPassword.length > 1024) {
        clearPassword();
        state.notice = "Enter the sample password for this local vault.";
        render();
        view.focus("unlock");
        return;
      }
    }
    const started = ++epoch;
    state = { ...emptyState(), phase: "opening" };
    render();
    view.focus("lock");
    try {
      const result = await bridge.invoke("demo_unlock", pendingPassword);
      if (started === epoch) clearPassword();
      const token = result?.session;
      const validToken = typeof token === "string" && token.length > 0 && token.length <= 128;
      if (started !== epoch || !pulse()) {
        if (validToken) {
          try {
            await bridge.invoke("demo_lock", { session: token });
          } catch {
            // The native owner may already have revoked this exact token.
          }
        }
        return;
      }
      if (!validToken) throw new Error("invalid native result");
      session = token;
      state.phase = "open";
      void search("");
      view.focus("search");
    } catch {
      if (started === epoch && pulse()) {
        await lock(view.takePassword
          ? "Couldn’t unlock. Check the sample password and make sure local Vaultwarden is running."
          : "Couldn’t unlock the sample vault.");
      }
    }
  }

  async function cancelArchive(source, preview) {
    if (source !== "archive" || !preview || !session) return;
    // The empty selection retires only this matching native decision.
    const fields = { session, source, preview, ordinals: [], keepBoth: [] };
    try { await bridge.invoke("demo_import_note", fields); }
    catch { /* The owner may have already revoked or superseded the preview. */ }
    finally { fields.preview = fields.session = ""; }
  }

  async function previewImport(source) {
    if (!view.allowImport || !pulse() || state.phase !== "open" || state.composer ||
        state.importPlan?.guide || ["adding", "receipt"].includes(state.importPlan?.phase) || !["one_password", "bitwarden", "archive"].includes(source)) return;
    clearSelection();
    previewToken = undefined;
    const plan = { source, phase: "loading" };
    state.importPlan = plan;
    render();
    const current = () => state.importPlan === plan;
    try {
      const scope = session;
      const result = await navigate("demo_import_preview", { session, source }, current);
      if (!current() || !pulse()) {
        if (scope === session) cancelArchive(source, result?.preview);
        return;
      }
      if (!validPreview(result, source)) throw new Error("Invalid sample preview");
      previewToken = result.preview;
      plan.rows = result.rows;
      plan.phase = result.preview ? "ready" : "imported";
    } catch {
      if (!current() || !pulse()) return;
      plan.phase = "error";
    }
    render();
  }

  async function showGuide() {
    const plan = state.importPlan;
    if (!view.allowImport || !pulse() || !plan || plan.guide || ["loading", "adding", "receipt"].includes(plan.phase)) return;
    const guide = { phase: "loading" };
    plan.guide = guide;
    render();
    view.focus("guide-back");
    const current = () => state.importPlan === plan && plan.guide === guide;
    try {
      const data = await navigate("demo_import_guide", { session }, current);
      if (!current() || !pulse()) return;
      if (!validGuide(data)) throw new Error("Invalid guide");
      guide.data = data;
      guide.phase = "ready";
    } catch {
      if (!current() || !pulse()) return;
      guide.phase = "error";
    }
    render();
    if (guide.data) view.focus("guide-category");
  }

  function backToPreview() {
    if (!pulse() || !state.importPlan?.guide) return;
    delete state.importPlan.guide;
    render();
    view.focus("open-guide");
  }

  function reviewImport() {
    if (!pulse() || !view.allowImport || !state.receipt || state.importPlan || state.composer || state.phase !== "open") return;
    clearOtp();
    revealVersion++;
    state.note = "";
    state.fields = [];
    state.reveal = "hidden";
    state.importPlan = { phase: "receipt" };
    render();
    view.focus("receipt-reading");
  }

  function closeImport() {
    if (!state.importPlan || state.importPlan.phase === "adding") return;
    const reviewing = state.importPlan.phase === "receipt";
    cancelArchive(state.importPlan.source, previewToken);
    previewToken = undefined;
    state.importPlan = null;
    render();
    view.focus(reviewing ? "review-import" : "sample-import");
  }

  async function confirmImport(ordinals, keepBoth = []) {
    const plan = state.importPlan;
    if (!pulse() || !previewToken || plan?.guide || plan?.phase !== "ready") return;
    if (!Array.isArray(ordinals) || !ordinals.length || ordinals.length > 4 ||
        new Set(ordinals).size !== ordinals.length) return;
    if (plan.source === "archive" && ordinals.length !== 1) return;
    const selected = Array.from(ordinals, ordinal => plan.rows.find(row => row.ordinal === ordinal));
    if (!selected.every(selectable)) return;
    const matches = selected.filter(row => row.collision);
    if (!Array.isArray(keepBoth) || keepBoth.length !== matches.length ||
        !matches.every(row => keepBoth.includes(row.ordinal))) return;
    const started = epoch;
    const args = { session, source: plan.source, preview: previewToken, ordinals: [...ordinals], keepBoth: [...keepBoth] };
    state.receipt = undefined;
    pendingImport = args;
    previewToken = undefined;
    plan.phase = "adding";
    render();
    const current = () => state.importPlan === plan;
    let ids;
    try {
      ids = await navigate("demo_import_note", args, current);
    } catch {
      // Check the source again before offering another confirmation.
    } finally {
      args.preview = args.session = "";
      if (pendingImport === args) pendingImport = undefined;
    }
    if (!current() || !pulse()) return;
    if (!Array.isArray(ids) || ids.length !== selected.length || new Set(ids).size !== ids.length ||
        !selected.every((row, index) => {
          const pattern = row.kind === "secure_note" ? /^session-note-[0-9a-f]{32}$/ : /^session-record-[0-9a-f]{32}$/;
          return typeof ids[index] === "string" && pattern.test(ids[index]) && !state.rows.some(item => item.id === ids[index]);
        })) {
      plan.phase = "unconfirmed";
      render();
      view.focus("import-close");
      return;
    }
    state.importPlan = null;
    await showCreated(started, ids[0], () => {
      // The ID prefix alone cannot distinguish a card from a Login.
      const verified = selected.every((row, index) => state.rows.some(item =>
        item.id === ids[index] && item.kind === (row.kind === "login" ? "sample_login" : row.kind)));
      if (!verified) {
        plan.phase = "unconfirmed";
        state.importPlan = plan;
        render();
        view.focus("import-close");
        return false;
      }
      state.receipt = importReceipt(plan, selected);
      return true;
    });
  }

  function beginNote() {
    if (!view.allowNotes || !pulse() || state.phase !== "open" || state.composer || state.importPlan) return;
    clearSelection();
    state.composer = "editing";
    render();
  }

  async function beginEdit() {
    const row = state.selected;
    if (!view.allowNotes || !pulse() || state.phase !== "open" || state.composer ||
        state.detail !== "ready" || !editable(row)) return;
    revealVersion++;
    state.note = "";
    state.fields = [];
    state.reveal = "hidden";
    state.composer = "opening";
    render();
    const current = () => state.selected === row && state.composer === "opening";
    let draft;
    try {
      draft = await navigate("demo_begin_edit", { session, id: row.id }, current);
      if (!current() || !pulse()) return;
      if (!validEdit(row, draft)) throw new Error("Invalid edit");
      revision = draft.revision;
      state.composer = "editing";
      render();
      view.fillEdit(draft);
      view.focus("draft-title");
    } catch {
      if (state.selected !== row || !pulse()) return;
      revision = undefined;
      state.composer = "error";
      render();
      view.focus("cancel-note");
    } finally {
      if (Array.isArray(draft?.record?.values)) draft.record.values.fill("");
    }
  }

  function requestRemoval(confirming) {
    if (!pulse() || !revision || state.composer !== (confirming ? "editing" : "confirming")) return;
    discardGenerated();
    state.composer = confirming ? "confirming" : "editing";
    render();
    view.focus(confirming ? "keep-item" : "remove-item");
  }

  async function finishEdit(command) {
    if (!pulse() || !revision) return;
    const removing = command === "demo_delete_item";
    if (state.composer !== (removing ? "confirming" : "editing")) return;
    const row = state.selected;
    const args = { session, id: row.id, revision };
    if (removing) {
      state.receipt = undefined;
      args.confirm = true;
    }
    revision = undefined;
    state.composer = "saving";
    pendingDraft = args;
    render();
    const current = () => state.selected === row && state.composer === "saving";
    let result;
    try {
      result = await navigate(command, args, current);
    } catch {
      // A rejected or interrupted operation must never be replayed.
    } finally {
      clearDraft(args);
      if (pendingDraft === args) pendingDraft = undefined;
    }
    if (!current() || !pulse()) return;
    if (result !== null) {
      state.composer = "error";
      render();
      view.focus("cancel-note");
      return;
    }
    state.composer = null;
    if (removing) {
      void search(state.query);
      if (state.phase === "open") view.focus("search");
    } else {
      render();
      view.focus("edit-item");
    }
  }

  function cancelNote() {
    if (state.composer !== "editing" && state.composer !== "error") return;
    discardGenerated();
    if (revision) return finishEdit("demo_cancel_edit");
    const refresh = Boolean(state.selected);
    state.composer = null;
    if (refresh) {
      void search(state.query);
      if (state.phase === "open") view.focus("search");
    } else {
      render();
      view.focus("new-note");
    }
  }

  async function saveNote(copy = false) {
    if (!pulse() || state.composer !== "editing") return;
    discardGenerated();
    const editing = state.selected;
    if (copy && (!view.allowNotes || !revision || editing?.kind !== "secure_note" || !editable(editing))) return;
    const draft = view.readDraft();
    if (!draft) return;
    if (copy) {
      if (foldedTitle(editing.title) === foldedTitle(draft.title)) {
        clearDraft(draft);
        view.requireCopyTitle(editing.title);
        return;
      }
    }
    const started = epoch;
    const current = () => started === epoch && state.composer === "saving";
    const record = Boolean(draft.record);
    const validId = record ? /^session-record-[0-9a-f]{32}$/ : /^session-note-[0-9a-f]{32}$/;
    if (editing) {
      if (!revision || (draft.record?.kind ?? "secure_note") !== editing.kind) return;
      draft.revision = revision;
      draft.id = editing.id;
      revision = undefined;
    }
    state.receipt = undefined;
    pendingDraft = draft;
    draft.session = session;
    state.composer = "saving";
    render();
    let id;
    try {
      const command = copy ? "demo_copy_note" : editing ? "demo_update_item" :
        record ? "demo_create_record" : "demo_create_note";
      id = await navigate(command, draft, current);
    } catch {
      // Never retry an unconfirmed create.
    } finally {
      clearDraft(draft);
      if (pendingDraft === draft) pendingDraft = undefined;
    }
    if (!current() || !pulse()) return;
    const unexpectedId = copy ? state.rows.some(row => row.id === id) : editing && editing.id !== id;
    if (typeof id !== "string" || !validId.test(id) || unexpectedId) {
      state.composer = "error";
      render();
      view.focus("cancel-note");
      return;
    }
    state.composer = null;
    await showCreated(started, id);
  }

  async function showCreated(started, id, verifyBatch) {
    render();
    view.focus("search");
    const nextSearch = searchVersion + 1;
    await search("", "");
    if (started !== epoch || nextSearch !== searchVersion || state.composer || state.importPlan) return;
    if (verifyBatch && !verifyBatch()) return;
    if (state.rows.some(row => row.id === id)) {
      view.focusCreated(id);
      await select(id);
    } else {
      view.focus("search");
    }
  }

  function filterByType(kind) {
    if (!view.allowNotes || typeof kind !== "string" || (kind && !Object.hasOwn(kinds, kind))) return;
    return search(state.query, kind);
  }

  async function search(query, filter = state.filter) {
    if (!pulse() || state.phase !== "open" || state.composer || state.importPlan) return;
    const started = epoch;
    const request = ++searchVersion;
    const isCurrent = () => started === epoch && request === searchVersion;
    clearSelection();
    state.query = query;
    state.filter = filter;
    state.rows = [];
    state.search = "loading";
    if (new TextEncoder().encode(query).length > 256) {
      state.search = "too-long";
      render();
      return;
    }
    render();
    try {
      const rows = await navigate("demo_search", { session, query }, isCurrent);
      if (!isCurrent() || !pulse()) return;
      if (!validRows(rows, view.allowNotes, Boolean(view.takePassword))) throw new Error("invalid native result");
      state.rows = filter ? rows.filter(row => row.kind === filter) : rows;
      state.search = "ready";
    } catch {
      if (!isCurrent() || !pulse()) return;
      state.search = "error";
    }
    render();
  }

  async function select(id) {
    if (!pulse() || state.phase !== "open" || state.composer || state.importPlan) return;
    const item = state.rows.find(row => row.id === id);
    if (!item) return;
    const started = epoch;
    clearSelection();
    const request = selectionVersion;
    const isCurrent = () => started === epoch && request === selectionVersion;
    state.selected = item;
    state.detail = "loading";
    render();
    try {
      await navigate("demo_select", { session, id }, isCurrent);
      if (!isCurrent() || !pulse()) return;
      state.detail = "ready";
    } catch {
      if (!isCurrent() || !pulse()) return;
      state.selected = null;
      state.detail = "error";
    }
    render();
    if (state.quick && state.detail === "ready") view.focusQuickDetail?.(id);
  }

  async function toggleOtp() {
    // A click on Hide must never request a replacement at an expiry boundary.
    const dismiss = state.otp?.phase === "loading" || state.otp?.phase === "visible";
    if (!view.allowOtp || !pulse() || state.phase !== "open" || state.detail !== "ready" ||
        state.composer || state.importPlan || !builtInLogin(state.selected)) return;
    if (dismiss) {
      clearOtp();
      render();
      return;
    }
    // Only one sensitive section may be visible, even with out-of-order IPC.
    revealVersion++;
    state.reveal = "hidden";
    state.fields = [];
    clearOtp("loading");
    const request = otpVersion;
    render();
    try {
      const result = await bridge.invoke("demo_totp", { session, id: state.selected.id });
      if (request !== otpVersion || !pulse()) return;
      const expires = result?.expires_at_ms;
      const remaining = expires - lastActivity;
      if (!Number.isSafeInteger(expires) || expires % otpPeriodMs !== 0 ||
          remaining <= 0 || remaining > otpPeriodMs || Object.keys(result).length !== 2 ||
          typeof result.code !== "string" || !/^[0-9]{6}$/.test(result.code)) {
        throw new Error("Invalid code response");
      }
      state.otp = { phase: "visible", code: result.code, expires, seconds: Math.ceil(remaining / 1000) };
      cancelExpiry = view.scheduleExpiry?.(remaining, () => {
        if (request !== otpVersion) return;
        clearOtp("expired");
        render();
      });
    } catch {
      if (request !== otpVersion || !pulse()) return;
      clearOtp("error");
    }
    render();
  }

  async function toggleReveal() {
    if (state.selected?.kind === "login") return;
    if (!pulse() || state.composer || state.importPlan || state.phase !== "open" || state.detail !== "ready" || !state.selected) return;
    clearOtp();
    const request = ++revealVersion;
    if (state.reveal === "visible" || state.reveal === "loading") {
      state.note = "";
      state.fields = [];
      state.reveal = "hidden";
      render();
      return;
    }
    const started = epoch;
    const { id, title, kind } = state.selected;
    state.reveal = "loading";
    render();
    try {
      const detail = await bridge.invoke("demo_reveal", { session, id });
      if (started !== epoch || request !== revealVersion || !pulse()) return;
      if (detail?.id !== id || detail.title !== title || detail.kind !== kind ||
          !Array.isArray(detail.fields) || detail.fields.length > 32 ||
          (isStructured(kind) && (detail.fields.length !== structured[kind].labels.length ||
            !structured[kind].labels.every((label, index) => {
              const field = detail.fields[index];
              return field?.label === label && Object.keys(field).length === 2 && validField(field) && validShortText(field.value);
            }))) ||
          (kind === "sample_password" && (detail.fields.length !== 1 || detail.fields[0]?.label !== "Password" ||
            Object.keys(detail.fields[0]).length !== 2 || !validField(detail.fields[0]) ||
            !validShortText(detail.fields[0].value))) ||
          (kind === "synced_login" && (Object.keys(detail).length !== 5 || detail.fields.length !== 3 ||
            !["Website", "Username", "Password"].every((label, index) => {
              const field = detail.fields[index];
              return field?.label === label && Object.keys(field).length === 2 && validField(field) &&
                field.value.trim() && !/[\u2028\u2029]/u.test(field.value);
            }))) ||
          (kind === "sample_login" && (detail.fields.length !== 3 ||
            !["Website", "Username", "Password"].every((label, index) => detail.fields[index]?.label === label))) ||
          (kind === "secure_note"
            ? typeof detail.note !== "string" || detail.note.length > 32768 || detail.fields.length !== 0
            : detail.note !== "" || !detail.fields.every(validField))) {
        throw new Error("invalid native result");
      }
      state.note = detail.note;
      state.fields = detail.fields;
      state.reveal = "visible";
    } catch {
      if (started !== epoch || request !== revealVersion || !pulse()) return;
      state.reveal = "error";
    }
    render();
  }

  return {
    start, unlock, lock, pulse, search: query => search(query), filterByType, select, toggleReveal, toggleOtp, quickAccess, viewVault, browseAll, conceal,
    previewImport, closeImport, reviewImport, confirmImport, showGuide, backToPreview,
    beginNote, cancelNote, beginEdit, requestRemoval, generate, useGenerated, discardGenerated,
    saveNote: () => saveNote(), copyNote: () => saveNote(true),
    removeItem: () => finishEdit("demo_delete_item"),
    retrySearch: () => search(state.query),
    windowFocused() {
      pulse();
      if (state.phase === "locked" && connected && !locking) view.focus("unlock");
    },
  };
}

function createView(doc, local, shortcut, idleSeconds, allowNotes, allowImport, otpEnabled) {
  const labels = local ? { ...commonKinds, ...localLogins } : kinds;
  const element = id => doc.getElementById(id);
  const gate = element("gate");
  const workspace = element("workspace");
  const query = element("search");
  const list = element("items");
  const typeFilter = allowNotes ? doc.createElement("select") : null;
  if (typeFilter) {
    typeFilter.id = "type-filter";
    typeFilter.autocomplete = "off";
    typeFilter.setAttribute("aria-label", "Filter by type");
    typeFilter.setAttribute("aria-controls", "items");
    const options = Object.entries(kinds).sort((a, b) => a[1].localeCompare(b[1], "en"));
    for (const [kind, label] of [["", "All types"], ...options]) {
      const option = doc.createElement("option");
      option.value = kind;
      option.textContent = label;
      typeFilter.append(option);
    }
    element("results-status").before(typeFilter);
  }
  const password = local ? doc.createElement("input") : null;
  if (password) {
    doc.title = "DeepHatch · Local Vaultwarden";
    doc.querySelector(".workspace-name").textContent = "Local Vaultwarden · Read only";
    element("gate-guidance").textContent =
      "Use only the generated sample password. This development vault locks when you leave the window or after " +
      (idleSeconds === 4 ? "4 seconds" : "5 minutes") + " without a search, selection or reveal.";
    const label = doc.createElement("label");
    label.htmlFor = "password";
    label.textContent = "Sample password";
    const account = doc.createElement("p");
    account.className = "local-account";
    account.textContent = "roundtrip@deephatch.test · 127.0.0.1:18281";
    password.id = "password";
    password.type = "password";
    password.autocomplete = "off";
    password.spellcheck = false;
    password.setAttribute("autocapitalize", "off");
    password.setAttribute("aria-describedby", "gate-status gate-guidance");
    element("unlock").before(account, label, password);
    gate.classList.add("local-vault");
  }
  const quickButton = element("quick-access");
  const preferences = element("settings-dialog");
  const detail = element("detail");
  quickButton.setAttribute("aria-keyshortcuts", "Meta+K Control+K");
  quickButton.title = shortcut || "In this window · ⌘K or Ctrl+K";
  element("quick-hint").textContent = quickButton.title;
  element("quick-hint").classList.toggle("sr-only", shortcut !== "Shortcut unavailable");
  const picker = element("guide-category");
  let guideData;
  const exampleToggle = element("example-toggle");
  function renderExample(reveal) {
    const fields = guideData?.categories[picker.selectedIndex]?.examples;
    const list = element("example-fields");
    list.replaceChildren();
    element("guide-example").hidden = !fields?.length;
    const visible = reveal && Boolean(fields?.length);
    exampleToggle.setAttribute("aria-expanded", String(visible));
    exampleToggle.textContent = visible ? "Hide example" : "Reveal example";
    for (const field of fields ?? []) {
      const label = doc.createElement("dt");
      const value = doc.createElement("dd");
      label.textContent = field.label;
      value.textContent = visible ? field.value : "Hidden";
      list.append(label, value);
    }
  }
  exampleToggle.addEventListener("click", () => {
    renderExample(exampleToggle.getAttribute("aria-expanded") !== "true");
  });
  function renderCategory() {
    renderExample(false);
    const details = element("guide-detail");
    details.replaceChildren();
    const category = guideData?.categories[picker.selectedIndex];
    if (!category) return;
    for (const [key, label] of Object.entries(guideFields)) {
      const term = doc.createElement("dt");
      const value = doc.createElement("dd");
      term.textContent = label;
      value.textContent = category[key];
      details.append(term, value);
    }
  }
  picker.addEventListener("change", renderCategory);

  function renderGuide(dialog, guide) {
    dialog.setAttribute("aria-labelledby", guide ? "guide-title" : "import-title");
    dialog.setAttribute("aria-describedby", guide ? "guide-help" : "import-help");
    element("preview-panel").hidden = element("preview-actions").hidden = Boolean(guide);
    element("guide-panel").hidden = element("guide-actions").hidden = !guide;
    element("guide-status").textContent = guide?.phase === "error" ? "Guide unavailable. Return to the preview to try again." :
      guide?.phase === "loading" ? "Loading guide…" : "";
    const data = guide?.data;
    if (guideData === data) return;
    guideData = data;
    element("guide-data").hidden = !data;
    element("guide-panel").scrollTop = 0;
    picker.replaceChildren();
    const checks = element("guide-checks");
    checks.replaceChildren();
    for (const row of data?.categories ?? []) {
      const option = doc.createElement("option");
      option.textContent = row.label;
      picker.append(option);
    }
    renderCategory();
    for (const check of data?.checks ?? []) {
      const heading = doc.createElement("h4");
      const action = doc.createElement("p");
      heading.textContent = check.label;
      action.textContent = check.action;
      checks.append(heading, action);
    }
  }

  function loginWarning(warning, source, blockedRow) {
    warning.className = "login-warning";
    if (blockedRow && source === "archive") {
      warning.textContent = "Password history cannot transfer. This Login stays in the original archive.";
    } else if (blockedRow) {
      const blocked = blockedLogin[source];
      const heading = doc.createElement("strong");
      heading.textContent = blocked.warning;
      warning.append(heading, " ", blocked.action, " Register a new passkey and test sign-in before removing the original.");
    } else {
      warning.textContent = "This import cannot transfer one-time password (OTP) setup or passkeys. If you use either, check access separately.";
    }
  }

  function renderReceipt(receipt, reviewing) {
    const banner = element("receipt-banner");
    const summary = element("receipt-summary");
    const dialog = element("receipt-dialog");
    const rows = element("receipt-rows");
    const counts = element("receipt-counts");
    banner.hidden = !receipt;
    const source = receipt?.source === "archive" ? "Fictional archive" : receipt?.source === "one_password" ? "1Password" : "Bitwarden";
    const added = receipt?.rows.filter(row => row.outcome === "added").length;
    const message = receipt ? added + " added from " + source : "";
    if (summary.textContent !== message) {
      summary.textContent = message;
      if (receipt) element("detail").scrollTop = 0;
    }
    if (!reviewing) {
      if (dialog.open) dialog.close();
      counts.textContent = "";
      rows.replaceChildren();
      return;
    }
    if (dialog.open) return;
    const totals = { added: 0, earlier: 0, skipped: 0, blocked: 0 };
    for (const row of receipt.rows) {
      totals[row.outcome]++;
      const item = doc.createElement("li");
      const label = doc.createElement("strong");
      label.textContent = row.ordinal + ". " + importKinds[row.kind];
      const status = doc.createElement("span");
      status.className = "receipt-outcome " + row.outcome;
      status.textContent = outcomeLabels[row.outcome];
      item.append(label, status);
      const reasons = row.omissions.filter(code => Object.hasOwn(omissions, code)).map(code => omissions[code]);
      if (reasons.length) {
        const loss = doc.createElement("p");
        loss.textContent = "Omitted · " + reasons.join(", ");
        item.append(loss);
      }
      if (row.kind === "login") {
        const warning = doc.createElement("p");
        loginWarning(warning, receipt.source, row.outcome === "blocked");
        item.append(warning);
      }
      rows.append(item);
    }
    counts.textContent = source + " · " + totals.added + " added now · " + totals.earlier +
      " earlier · " + totals.skipped + " not selected · " + totals.blocked + " blocked";
    dialog.showModal();
    element("receipt-reading").scrollTop = 0;
  }

  function renderImport(plan) {
    const dialog = element("import-dialog");
    renderGuide(dialog, plan?.guide);
    element("open-guide").disabled = ["loading", "adding"].includes(plan?.phase);
    const source = element("import-source");
    const rows = element("import-rows");
    rows.replaceChildren();
    source.value = plan?.source ?? "one_password";
    source.disabled = element("import-close").disabled = plan?.phase === "adding";
    element("import-confirm").disabled = true;
    element("import-limit").hidden = true;
    element("import-confirm").removeAttribute("aria-describedby");
    const canSelect = !plan?.guide && plan?.phase === "ready";
    const archive = plan?.source === "archive";
    element("import-help").textContent = archive
      ? "Choose one item. Notes 1 and 2 share a title. Login 4 uses a fictional site. Locking removes added items."
      : "Choose one or more eligible items to add to this session. No files are opened. Locking removes added items.";
    element("import-all").hidden = archive || !canSelect || !plan.rows.some(row => selectable(row) && !row.collision);
    element("import-all").textContent = plan?.rows?.some(row => row.collision) ? "Select non-matches" : "Select all eligible";
    element("import-count").textContent = canSelect ? "0 selected" : "";
    const status = element("import-status");
    status.textContent = "";
    if (!plan) {
      if (dialog.open) dialog.close();
      return;
    }
    if (!dialog.open) dialog.showModal();
    if (plan.rows) {
      let available = 0;
      for (const row of plan.rows) {
        const item = doc.createElement("li");
        const name = doc.createElement("strong");
        name.textContent = row.ordinal + ". " + importKinds[row.kind];
        const action = doc.createElement("span");
        if (selectable(row)) {
          available++;
          const label = doc.createElement("label");
          const choice = doc.createElement("input");
          choice.type = archive ? "radio" : "checkbox";
          choice.name = "sample-item";
          choice.value = String(row.ordinal);
          choice.disabled = !canSelect || row.collision;
          label.append(choice, name);
          item.className = "eligible";
          if (row.collision) {
            item.classList.add("collision");
            const warning = doc.createElement("span");
            warning.id = "match-warning-" + row.ordinal;
            warning.className = "match-warning";
            warning.textContent = "A vault item has the same title. To add a separate copy, check Keep both, then select this row. The original stays unchanged.";
            const consent = doc.createElement("label");
            const keep = doc.createElement("input");
            keep.type = "checkbox";
            keep.name = "keep-both";
            keep.disabled = !canSelect;
            keep.value = choice.value;
            keep.setAttribute("aria-label", "Keep both for " + name.textContent);
            keep.setAttribute("aria-describedby", warning.id);
            consent.append(keep, "Keep both");
            choice.setAttribute("aria-describedby", warning.id);
            keep.addEventListener("change", () => {
              choice.disabled = !canSelect || !keep.checked;
              choice.checked = false;
            });
            item.append(warning, consent, label);
          } else {
            action.textContent = "Eligible";
            item.append(label, action);
          }
        } else {
          const unsupported = row.mapping === "unsupported";
          const decision = unsupported ? "Unsupported record" : "Review separately";
          // Factor markers have dedicated guidance below the decision.
          const reasons = row.omissions.filter(code => Object.hasOwn(omissions, code) && (!unsupported || code !== "unsupported_type"))
            .map(code => omissions[code]).join(", ");
          action.textContent = row.imported ? "Already added" : decision + (reasons ? " · " + reasons : "");
          item.append(name, action);
        }
        if (row.kind === "login") {
          const warning = doc.createElement("span");
          warning.id = "login-warning-" + row.ordinal;
          loginWarning(warning, plan.source, row.mapping === "review");
          for (const input of item.querySelectorAll("input")) {
            const previous = input.getAttribute("aria-describedby");
            input.setAttribute("aria-describedby", previous ? previous + " " + warning.id : warning.id);
          }
          item.append(warning);
        }
        rows.append(item);
      }
      const added = plan.rows.filter(row => row.imported).length;
      status.textContent = plan.rows.length + " items · " + available + " eligible · " + added + " added · " +
        (plan.rows.length - available - added) + " omitted";
    }
    const message = {
      loading: "Checking the sample…", adding: "Adding selection…",
      imported: archive ? "All 3 eligible items added in this session." : "All 4 eligible items added in this session. Choose another sample or close.",
      error: "Couldn’t preview this sample. Choose another source or close.",
      unconfirmed: "Couldn’t confirm the import. Check the list before trying again.",
    }[plan.phase];
    if (message) status.textContent = message;
  }

  const composer = element("composer");
  const draftTitle = element("draft-title");
  const draftNote = element("draft-note");
  const error = element("compose-error");
  const copyMessage = "Give the copy a different title. Try adding a word or a number.";
  let conflictingTitle;
  draftTitle.addEventListener("input", () => {
    if (error.textContent === copyMessage && draftTitle.value.trim() && foldedTitle(draftTitle.value) !== conflictingTitle) {
      error.textContent = "";
      conflictingTitle = undefined;
    }
  });
  const draftKind = element("draft-kind");
  const loginTemplate = element("login-template");
  if (allowNotes && !local) {
    loginTemplate.replaceWith(loginTemplate.content.cloneNode(true));
    const additional = doc.createElement("optgroup");
    additional.label = "More sample types";
    for (const [kind, type] of Object.entries(structured)) {
      const option = doc.createElement("option");
      option.value = kind;
      option.textContent = type.name;
      additional.append(option);
    }
    draftKind.append(additional);
  } else {
    for (const option of [...draftKind.options]) if (hasPassword(option.value)) option.remove();
  }
  const credentialDraft = element("credential-draft");
  const groups = [...composer.querySelectorAll("[data-kind]")];
  const structuredDraft = element("structured-draft");
  function resetStructured() {
    if (!structuredDraft) return;
    for (const input of structuredDraft.querySelectorAll("input")) input.value = "";
    structuredDraft.replaceChildren();
    structuredDraft.dataset.kind = "";
    if (!isStructured(draftKind.value) || draftTitle.readOnly) return;
    structuredDraft.dataset.kind = draftKind.value;
    const type = structured[draftKind.value];
    const hint = doc.createElement("p");
    hint.id = "structured-hint";
    hint.textContent = type.hint ?? "All fields are required. Use fictional details only.";
    structuredDraft.append(hint);
    type.labels.forEach((name, index) => {
      const label = doc.createElement("label");
      label.textContent = name;
      const input = doc.createElement("input");
      input.type = type.masked?.includes(index) ? "password" : "text";
      input.required = true;
      input.maxLength = 129;
      input.autocomplete = "off";
      input.spellcheck = false;
      input.setAttribute("autocorrect", "off");
      input.setAttribute("autocapitalize", "off");
      input.setAttribute("aria-describedby", "structured-hint compose-error");
      label.append(input);
      structuredDraft.append(label);
    });
  }

  function resetDetails() {
    conflictingTitle = undefined;
    error.textContent = "";
    resetStructured();
    if (credentialDraft) {
      const standalone = draftKind.value === "sample_password";
      credentialDraft.dataset.kind = standalone ? "sample_password" : "sample_login";
      for (const label of credentialDraft.querySelectorAll("[data-login-only]")) label.hidden = standalone;
      element("login-hint").textContent = standalone ?
        "Use a made-up password without a website or username. You can also generate one below." :
        "Use fictional details only. Enter a site name like “garden” for garden.example.invalid. This sample cannot sign you in.";
    }
    for (const group of groups) {
      group.hidden = group.dataset.kind !== draftKind.value;
      for (const input of group.querySelectorAll("input, textarea")) {
        input.value = "";
        input.disabled = group.hidden || draftTitle.readOnly || Boolean(input.closest("[data-login-only][hidden]"));
      }
    }
  }
  draftKind.addEventListener("change", resetDetails);
  resetDetails();

  function readRecord(title, kind) {
    const record = { kind };
    if (isStructured(kind)) {
      const inputs = structuredDraft.querySelectorAll("input");
      const values = [];
      for (const [index, label] of structured[kind].labels.entries()) {
        const input = inputs[index];
        if (!validShortText(input.value)) {
          error.textContent = "Enter a value for “" + label + "” of up to 128 UTF-8 bytes without control characters.";
          input.focus();
          return;
        }
        values.push(input.value);
      }
      return { title, record: { kind, values } };
    }
    const names = recordKeys[kind];
    const rules = {
      website: [siteName, "Use 1–32 lowercase letters or digits. Hyphens are allowed between them."],
      username: [userName, "Use 1–32 letters A–Z, digits, dots, underscores or hyphens for the username."],
      digits: [/^[0-9]{4}$/, "Invent exactly four digits."],
      month: [/^(0[1-9]|1[0-2])$/, "Enter a month from 01 to 12."],
      year: [/^20[0-9]{2}$/, "Enter a year from 2000 to 2099."],
      alias: [/^[a-zA-Z0-9_-]{1,32}$/, "Use 1–32 letters A–Z, digits, hyphens or underscores for the alias."],
    };
    for (const name of names) {
      const input = element("draft-" + name);
      const value = input.value;
      const rule = rules[name];
      if (rule ? !rule[0].test(value) : !validShortText(value)) {
        error.textContent = rule ? rule[1] : name === "password" ?
          "Invent a nonblank password up to 128 UTF-8 bytes without control characters." :
          "Enter a made-up name up to 128 UTF-8 bytes without control characters.";
        input.focus();
        return;
      }
      record[name] = value;
    }
    return { title, record };
  }
  let lastRows;

  function drawRows(rows) {
    if (rows === lastRows) return;
    // Keep the one detail subtree connected when replacing the list.
    if (list.contains(detail)) workspace.append(detail);
    lastRows = rows;
    const titleCounts = new Map();
    for (const row of rows) titleCounts.set(row.title, (titleCounts.get(row.title) ?? 0) + 1);
    list.replaceChildren(...rows.map((row, index) => {
      const li = doc.createElement("li");
      const button = doc.createElement("button");
      const icon = doc.createElement("span");
      const caption = doc.createElement("span");
      const title = doc.createElement("span");
      const meta = doc.createElement("span");
      const duplicate = titleCounts.get(row.title) > 1;
      button.type = "button";
      button.className = "item";
      button.dataset.item = row.id;
      if (duplicate) button.setAttribute("aria-label", [row.title, labels[row.kind], row.id].join(" "));
      button.tabIndex = index === 0 ? 0 : -1;
      button.setAttribute("aria-pressed", "false");
      icon.className = "item-icon " + (isStructured(row.kind) ? "structured" : row.kind);
      icon.setAttribute("aria-hidden", "true");
      caption.className = "item-caption";
      title.className = "item-title";
      title.textContent = row.title;
      meta.className = duplicate ? "item-meta identifier" : "item-meta";
      meta.textContent = duplicate ? row.id : labels[row.kind];
      caption.append(title, meta);
      button.append(icon, caption);
      li.append(button);
      return li;
    }));
  }

  function focusItem(item) {
    if (!item) return;
    for (const row of list.querySelectorAll("button[data-item]")) row.tabIndex = row === item ? 0 : -1;
    item.focus();
  }

  const allowOtp = allowNotes && allowImport && otpEnabled && !local;
  function countdown(seconds) {
    element("otp-countdown").textContent = seconds ? "Expires in " + seconds + (seconds === 1 ? " second" : " seconds") : "";
  }

  function renderOtp(state) {
    const enabled = allowOtp && state.detail === "ready" && builtInLogin(state.selected);
    const phase = enabled ? state.otp?.phase : undefined;
    const visible = phase === "visible";
    element("otp-card").hidden = !enabled;
    const button = element("otp-toggle");
    button.setAttribute("aria-expanded", String(visible));
    button.textContent = visible ? "Hide code" : phase === "loading" ? "Cancel code" : "Reveal code";
    element("otp-content").hidden = !visible;
    element("otp-code").textContent = visible ? state.otp.code : "";
    countdown(visible ? state.otp.seconds : 0);
    element("otp-status").textContent = {
      expired: "Code expired. Reveal a new code when needed.",
      loading: "Getting a sample code…",
      error: "Code unavailable. Try again.",
    }[phase] ?? "";
  }

  return {
    quickButton, nativeShortcut: Boolean(shortcut),
    preferencesOpen: () => preferences.open,
    closePreferences() { if (preferences.open) preferences.close(); },
    allowNotes, allowImport, allowOtp, countdown,
    generatorActive: () => hasPassword(draftKind.value) && !element("generator").hidden,
    replaceDraftPassword(value) { element("draft-password").value = value; },
    generatorStatus(phase) {
      if (!allowNotes) return;
      const closed = phase === "closed";
      element("generator").hidden = closed;
      element("open-generator").textContent = closed ? "Generate password" : "Close generator";
      element("open-generator").setAttribute("aria-expanded", String(!closed));
      element("generate").textContent = phase === "ready" ? "Regenerate" : "Generate";
      element("generate").setAttribute("aria-disabled", String(phase === "pending"));
      element("use-generated").disabled = phase !== "ready";
      element("generation-status").textContent = {
        pending: "Generating…", ready: "Ready to use · value hidden", error: "Couldn’t generate a value. Try again.",
      }[phase] ?? "";
    },
    scheduleExpiry(ms, expire) {
      const timer = setTimeout(expire, ms);
      return () => clearTimeout(timer);
    },
    focusQuickDetail(id) {
      if (doc.hasFocus() && doc.activeElement?.dataset.item === id) {
        detail.tabIndex = -1;
        detail.focus();
      }
    },
    focusCreated(id) {
      if (doc.hasFocus()) focusItem([...list.querySelectorAll("button[data-item]")].find(row => row.dataset.item === id));
    },
    fillEdit(draft) {
      draftKind.value = draft.kind;
      draftTitle.value = draft.title;
      resetDetails();
      if (draft.kind === "secure_note") draftNote.value = draft.note;
      else if (isStructured(draft.kind)) {
        structuredDraft.querySelectorAll("input").forEach((input, index) => { input.value = draft.record.values[index]; });
      } else for (const name of recordKeys[draft.kind]) element("draft-" + name).value = draft.record[name];
    },
    requireCopyTitle(original) {
      conflictingTitle = foldedTitle(original);
      error.textContent = copyMessage;
      draftTitle.focus();
    },
    readDraft() {
      const title = draftTitle.value;
      const note = draftNote.value;
      const size = text => new TextEncoder().encode(text).length;
      if (!title.trim() || size(title) > 128 || /[\x00-\x1f\x7f-\x9f]/.test(title)) {
        error.textContent = "Enter a title of up to 128 UTF-8 bytes without control characters.";
        draftTitle.focus();
      } else if (draftKind.value !== "secure_note") {
        return readRecord(title, draftKind.value);
      } else if (!note.trim() || size(note) > 8192 || /[\x00-\x08\x0b-\x1f\x7f-\x9f]/.test(note)) {
        error.textContent = "Enter note text of up to 8,192 UTF-8 bytes. Only tabs and line breaks are allowed as controls.";
        draftNote.focus();
      } else {
        return { title, note };
      }
    },
    clearPassword() {
      if (password) password.value = "";
    },
    takePassword: password && (() => {
      const bytes = new TextEncoder().encode(password.value);
      password.value = "";
      return bytes;
    }),
    focus(id) {
      if (doc.hidden || !doc.hasFocus()) return;
      const target = id === "unlock" && password ? password : element(id);
      // Pending and unconfirmed locks must keep both unlock controls disabled.
      if (id === "unlock" && target.disabled) element("gate-status").focus();
      else target.focus();
    },
    focusItem,
    render(state, { connected, connecting, locking }) {
      const open = state.phase === "open";
      const opening = state.phase === "opening";
      const quick = open && state.quick;
      doc.documentElement.dataset.view = quick ? "quick" : "vault";
      quickButton.hidden = !open || quick;
      element("quick-hint").hidden = !open || quick;
      element("type-shortcuts").hidden = !open || !allowNotes;
      for (const choice of doc.querySelectorAll("button[data-filter]")) {
        choice.setAttribute("aria-pressed", String(choice.dataset.filter === state.filter));
      }
      quickButton.disabled = !connected || opening || locking;
      quickButton.setAttribute("aria-pressed", String(quick));
      element("view-vault").hidden = !quick;
      const vaultLabel = element("view-vault-label");
      if (vaultLabel) vaultLabel.textContent = quick && state.detail === "ready" ? "View in vault" : "Back to vault";
      element("browse-all").hidden = !open;
      element("clear-search").hidden = !state.query;
      for (const lock of doc.querySelectorAll("[data-lock]")) lock.hidden = !open;
      element("settings").disabled = opening || locking;
      element("sample-import").hidden = !open || !allowImport;
      const reviewing = state.importPlan?.phase === "receipt";
      renderImport(reviewing ? null : state.importPlan);
      renderReceipt(state.receipt, reviewing);
      element("new-note").hidden = !open || !allowNotes;
      const editing = Boolean(state.composer && state.selected);
      const confirming = state.composer === "confirming";
      const openingEdit = state.composer === "opening";
      const saving = state.composer === "saving" || openingEdit;
      element("edit-item").hidden = !open || !allowNotes || state.detail !== "ready" || !editable(state.selected);
      element("compose-title").textContent = editing ? "Edit item" : "New Item";
      element("type-hint").textContent = editing ? "Item type cannot be changed." : "Changing type clears the details below.";
      element("remove-item").hidden = !editing || state.composer !== "editing";
      const canCopy = allowNotes && state.composer === "editing" && state.selected?.kind === "secure_note" &&
        editable(state.selected);
      element("copy-note").hidden = element("copy-help").hidden = !canCopy;
      element("note-form").hidden = confirming;
      element("remove-confirmation").hidden = !confirming;
      element("remove-help").textContent = confirming ?
        "“" + state.selected.title + "” will be removed from this sample session. This cannot be undone." : "";
      composer.setAttribute("aria-labelledby", confirming ? "remove-heading" : "compose-title");
      composer.setAttribute("aria-describedby", confirming ? "remove-help" : "compose-help");
      draftTitle.readOnly = draftNote.readOnly = saving || state.composer === "error";
      draftKind.disabled = editing || draftTitle.readOnly;
      if (allowNotes) element("open-generator").disabled = draftTitle.readOnly;
      element("save-note").disabled = draftTitle.readOnly;
      element("save-note").textContent = openingEdit ? "Opening…" :
        editing ? (saving ? "Working…" : "Save changes") : saving ? "Adding…" : "Add to sample vault";
      element("cancel-note").disabled = saving;
      element("cancel-note").textContent = state.composer === "error" ? "Close" : "Cancel";
      if (!state.composer || saving) {
        draftTitle.value = "";
        if (!state.composer) draftKind.value = "secure_note";
        resetDetails();
      }
      if (state.composer === "error") error.textContent = editing ?
        "Couldn’t verify this item. Close and select it again." : "Couldn’t confirm the item. Check the list before trying again. The sample vault holds 25 items.";
      if (state.composer && !composer.open) composer.showModal();
      if (!state.composer && composer.open) composer.close();
      gate.hidden = open;
      workspace.hidden = !open;
      element("lock").hidden = !(open || opening);
      if (opening) element("lock").setAttribute("aria-describedby", "gate-title");
      else element("lock").removeAttribute("aria-describedby");
      element("unlock").disabled = !connected || locking || opening;
      if (password) password.disabled = !connected || locking || opening || open;
      element("unlock").textContent = opening ? "Opening…" : local ? "Unlock vault" : "Unlock sample vault";
      element("gate-title").textContent = local
        ? opening ? "Syncing local vault…" : "Unlock local vault"
        : opening ? "Opening the sample vault" : "Sample vault locked";
      element("gate-status").textContent = state.notice ||
        (connecting ? "Preparing native window…" : locking ? "Locking…" : "");

      if (query.value !== state.query) query.value = state.query;
      if (typeFilter && typeFilter.value !== state.filter) typeFilter.value = state.filter;
      drawRows(state.rows);
      let host = workspace;
      for (const row of list.querySelectorAll("button[data-item]")) {
        const active = row.dataset.item === state.selected?.id;
        row.setAttribute("aria-pressed", String(active));
        row.setAttribute("aria-controls", "detail");
        row.setAttribute("aria-expanded", String(active));
        if (active && !quick) host = row.parentElement;
      }
      if (detail.parentElement !== host) host.append(detail);
      const results = element("results-status");
      const readyWithItems = state.search === "ready" && state.rows.length > 0;
      element("item-count").textContent = state.search === "ready" ? String(state.rows.length) : "";
      element("retry").hidden = state.search !== "error";
      results.classList.toggle("sr-only", readyWithItems);
      results.textContent = {
        idle: "", loading: "Loading vault items…", error: "Couldn’t load vault items.",
        "too-long": "Search is too long. Shorten the query.",
        ready: readyWithItems ? (state.rows.length === 1 ? "1 result" : state.rows.length + " results") :
          state.filter ? (state.query ? "No matches. Change the type or search." : "No items of this type.") :
          state.query ? "No items match this search." : "The sample vault is empty.",
      }[state.search];

      const ready = state.detail === "ready";
      const note = ready && state.selected.kind === "secure_note";
      element("detail-ready").hidden = !ready;
      element("detail-placeholder").hidden = ready;
      element("detail").setAttribute("aria-labelledby", ready ? "detail-title" : "placeholder-title");
      element("item-kind").textContent = ready ? labels[state.selected.kind] : "";
      element("detail-title").textContent = ready ? state.selected.title : "";
      element("item-id").textContent = ready ? state.selected.id : "";
      element("placeholder-title").textContent =
        state.detail === "loading" ? "Selecting item…" : "Select an item";
      element("placeholder-description").hidden = state.detail !== "idle" || !state.rows.length;
      element("detail-status").textContent = state.detail === "error" ? "Couldn’t select that item. Try again." : "";

      renderOtp(state);
      const unavailable = ready && state.selected.kind === "login";
      const login = ready && ["sample_login", "synced_login"].includes(state.selected.kind);
      const standalone = ready && state.selected.kind === "sample_password";
      const subject = login ? "login and password" : standalone ? "password" : note ? "note" :
        ready ? labels[state.selected.kind].toLowerCase() + " details" : "";
      const revealed = ready && state.reveal === "visible";
      element("note-card").hidden = !ready;
      element("note-label").textContent = note ? "Secure note" : ready ? labels[state.selected.kind] + " details" : "";
      const button = element("reveal");
      button.hidden = unavailable;
      if (!local && ready) {
        const duplicate = state.rows.some(row => row.title === state.selected.title && row.id !== state.selected.id);
        button.setAttribute("aria-describedby", duplicate ? "detail-title item-id" : "detail-title");
      } else {
        button.removeAttribute("aria-describedby");
      }
      button.setAttribute("aria-expanded", String(revealed));
      button.textContent = state.reveal === "loading" ? "Cancel reveal" : (revealed ? "Hide " : "Reveal ") + subject;
      element("login-mask").hidden = !(login || standalone || (ready && isStructured(state.selected.kind))) || revealed;
      element("revealed-content").hidden = !revealed;
      element("note-body").hidden = !revealed || !note;
      element("note-body").textContent = revealed && note ? state.note : "";
      const fields = element("item-fields");
      fields.replaceChildren();
      fields.hidden = !revealed || note || !state.fields.length;
      if (!fields.hidden) {
        for (const { label, value } of state.fields) {
          const term = doc.createElement("dt");
          term.textContent = label;
          const definition = doc.createElement("dd");
          definition.dir = "auto";
          definition.textContent = value;
          fields.append(term, definition);
        }
      }
      const localRecord = local && ready && ["card", "identity"].includes(state.selected.kind);
      element("note-status").textContent = ready ? {
        hidden: unavailable ? "This Login is unavailable in the read-only client." :
          login ? "Website, username and password are hidden." :
          standalone ? "Password is hidden." : note ? "Note contents are hidden." : "Details are hidden.",
        visible: note || state.fields.length ? "" : localRecord
          ? "No supported " + state.selected.kind + " fields were returned. Open DeepHatch Native Demo for filled examples."
          : "No " + subject + " are available for this item.",
        loading: "Loading " + subject + "…",
        error: "Couldn’t reveal the " + subject + ". Try again.",
      }[state.reveal] : "";
    },
  };
}

function setupGenerator(doc, demo) {
  const get = id => doc.getElementById(id);
  const open = get("open-generator");
  if (!open) return;
  const mode = get("generation-mode");
  const length = get("generation-length");
  const words = get("generation-words");
  const digits = get("generation-digits");
  const symbols = get("generation-symbols");
  for (let size = 16; size <= 64; size++) {
    const option = doc.createElement("option");
    option.textContent = String(size);
    length.append(option);
  }
  const discard = () => {
    demo.discardGenerated();
    open.focus();
  };
  const configure = () => {
    demo.discardGenerated(false);
    get("random-options").hidden = mode.value !== "password";
    get("phrase-options").hidden = mode.value !== "passphrase";
  };
  open.addEventListener("click", () => {
    if (!get("generator").hidden) return discard();
    mode.value = "password";
    length.value = "24";
    digits.checked = symbols.checked = true;
    words.value = "10";
    configure();
    mode.focus();
  });
  get("draft-kind").addEventListener("change", () => demo.discardGenerated());
  get("draft-password").addEventListener("input", () => demo.discardGenerated());
  get("generator").addEventListener("change", configure);
  get("generate").addEventListener("click", event => {
    if (event.currentTarget.getAttribute("aria-disabled") === "true") return;
    void demo.generate(mode.value === "passphrase" ? { mode: mode.value, words: Number(words.value) } :
      { mode: mode.value, length: Number(length.value), digits: digits.checked, symbols: symbols.checked });
  });
  get("use-generated").addEventListener("click", demo.useGenerated);
  get("discard-generated").addEventListener("click", discard);
}

function setupAppearance(doc, demo) {
  const get = id => doc.getElementById(id);
  const settings = get("settings-dialog");
  const theme = get("theme");
  const appearance = get("appearance");
  const scale = get("scale");
  const density = get("density");
  // Display preferences stay in this window, independent of the vault session.
  function apply() {
    const root = doc.documentElement;
    if (appearance.value === "system") delete root.dataset.theme;
    else root.dataset.theme = appearance.value;
    root.dataset.density = density.value;
    root.dataset.scale = scale.value;
    const label = appearance.selectedOptions[0].textContent;
    get("theme-label").textContent = label;
    theme.title = "Change theme · " + label;
  }
  for (const control of [appearance, scale, density]) control.addEventListener("change", apply);
  theme.setAttribute("aria-describedby", "theme-label");
  theme.addEventListener("click", () => {
    appearance.selectedIndex = (appearance.selectedIndex + 1) % appearance.options.length;
    apply();
  });
  get("settings").addEventListener("click", () => {
    if (!demo.pulse() || doc.querySelector("dialog[open]")) return;
    demo.conceal();
    settings.showModal();
    appearance.focus();
  });
  get("settings-close").addEventListener("click", () => settings.close());
  for (const lock of doc.querySelectorAll("[data-lock]")) {
    lock.addEventListener("click", () => { void demo.lock(); });
  }
  apply();
}

function mount(win) {
  const doc = win.document;
  const ipc = win.__TAURI__;
  const view = createView(doc, win.__DEEPHATCH_LOCAL__ === true, win.__DEEPHATCH_QUICK__, win.__DEEPHATCH_IDLE__,
    win.__DEEPHATCH_SAMPLE_NOTES__ === true && win.__DEEPHATCH_LOCAL__ !== true,
    win.__DEEPHATCH_IMPORT__ === true && win.__DEEPHATCH_LOCAL__ !== true,
    win.__DEEPHATCH_OTP__ === true);
  const demo = createDemoSession({
    invoke: (command, fields) => ipc.core.invoke(command, fields),
    listen: (event, callback) => ipc.event.listen(event, callback),
  }, view);
  setupGenerator(doc, demo);
  setupAppearance(doc, demo);
  const items = doc.getElementById("items");
  const search = doc.getElementById("search");
  const workspace = doc.getElementById("workspace");
  const button = id => doc.getElementById(id);

  button("otp-toggle").addEventListener("click", () => { void demo.toggleOtp(); });
  button("sample-import").addEventListener("click", () => { void demo.previewImport("one_password"); });
  button("import-source").addEventListener("change", event => { void demo.previewImport(event.target.value); });
  button("import-dialog").addEventListener("cancel", event => { event.preventDefault(); void demo.lock(); });
  button("open-guide").addEventListener("click", () => { void demo.showGuide(); });
  button("guide-back").addEventListener("click", demo.backToPreview);
  button("review-import").addEventListener("click", demo.reviewImport);
  button("receipt-close").addEventListener("click", demo.closeImport);
  button("receipt-dialog").addEventListener("cancel", event => { event.preventDefault(); void demo.lock(); });
  button("import-close").addEventListener("click", demo.closeImport);
  const choices = () => [...button("import-rows").querySelectorAll('input[name="sample-item"]:enabled')];
  const bulkChoices = () => choices().filter(input => !input.closest(".collision"));
  function updateSelection() {
    const selected = choices().filter(input => input.checked);
    const hasMatches = button("import-rows").querySelector(".collision");
    const all = bulkChoices().every(input => input.checked);
    button("import-all").textContent = hasMatches ? (all ? "Clear non-matches" : "Select non-matches") :
      (all ? "Clear selection" : "Select all eligible");
    button("import-count").textContent = selected.length + " selected";
    const confirm = button("import-confirm");
    confirm.disabled = !selected.length;
    const warnings = selected.map(input => input.getAttribute("aria-describedby")).filter(Boolean);
    button("import-limit").hidden = !warnings.some(ids => ids.includes("login-warning-"));
    confirm.setAttribute("aria-describedby", ["import-count", ...warnings].join(" "));
  }
  button("import-all").addEventListener("click", () => {
    const inputs = bulkChoices();
    const check = inputs.some(input => !input.checked);
    for (const input of inputs) input.checked = check;
    updateSelection();
  });
  button("import-rows").addEventListener("change", updateSelection);
  button("import-confirm").addEventListener("click", () => {
    const selected = choices().filter(input => input.checked);
    const keepBoth = selected.filter(input => input.closest("li").querySelector('input[name="keep-both"]:checked:enabled'));
    void demo.confirmImport(selected.map(input => Number(input.value)), keepBoth.map(input => Number(input.value)));
  });
  button("edit-item").addEventListener("click", () => { void demo.beginEdit(); });
  button("remove-item").addEventListener("click", () => demo.requestRemoval(true));
  button("keep-item").addEventListener("click", () => demo.requestRemoval(false));
  button("confirm-remove").addEventListener("click", () => { void demo.removeItem(); });
  button("new-note").addEventListener("click", demo.beginNote);
  button("cancel-note").addEventListener("click", demo.cancelNote);
  button("composer").addEventListener("cancel", event => { event.preventDefault(); void demo.lock(); });
  // Keep fictional credentials outside a submittable browser form.
  button("copy-note").addEventListener("click", () => { void demo.copyNote(); });
  button("save-note").addEventListener("click", () => { void demo.saveNote(); });
  button("note-form").addEventListener("keydown", event => {
    if (!event.isComposing && event.key === "Enter" && event.target.tagName === "INPUT" && !event.target.closest("#generator")) {
      event.preventDefault();
      // A note edit offers two different write actions. Require a button choice.
      if (!event.repeat && button("copy-note").hidden) button("save-note").click();
    }
  });
  view.quickButton.addEventListener("click", demo.quickAccess);
  button("view-vault").addEventListener("click", demo.viewVault);
  button("browse-all").addEventListener("click", demo.browseAll);
  button("clear-search").addEventListener("click", () => {
    void demo.search("");
    view.focus("search");
  });
  for (const choice of doc.querySelectorAll("button[data-filter]")) {
    choice.addEventListener("click", () => { void demo.filterByType(choice.dataset.filter); });
  }
  button("unlock").addEventListener("click", () => { void demo.unlock(); });
  button("lock").addEventListener("click", () => { void demo.lock(); });
  button("retry").addEventListener("click", () => { view.focus("search"); void demo.retrySearch(); });
  button("reveal").addEventListener("click", () => { void demo.toggleReveal(); });
  button("type-filter")?.addEventListener("change", event => { void demo.filterByType(event.target.value); });
  search.addEventListener("input", () => { void demo.search(search.value); });
  items.addEventListener("click", event => {
    const row = event.target.closest("button[data-item]");
    if (row) {
      view.focusItem(row);
      void demo.select(row.dataset.item);
    }
  });

  win.addEventListener("keydown", event => {
    if (!demo.pulse()) { event.preventDefault(); return; }
    if (!event.isComposing && event.target === button("password") && event.key === "Enter") {
      event.preventDefault();
      if (!event.repeat) void demo.unlock();
      return;
    }
    if (event.key === "Escape" && (!button("lock").hidden || button("password"))) {
      event.preventDefault();
      void demo.lock();
      return;
    }
    if (view.preferencesOpen()) return;
    if (!event.isComposing && event.metaKey !== event.ctrlKey && !event.shiftKey &&
        !event.altKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (!event.repeat) demo.quickAccess();
      return;
    }
    if (workspace.hidden || event.isComposing || button("composer").open || button("import-dialog").open || button("receipt-dialog").open) return;
    if (event.key.toLowerCase() === "f" && event.metaKey !== event.ctrlKey && !event.altKey && !event.shiftKey) {
      event.preventDefault();
      view.focus("search");
      return;
    }
    if (event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
    const rows = [...items.querySelectorAll("button[data-item]")];
    if (event.target === button("detail") && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      view.focusItem(rows.find(row => row.getAttribute("aria-pressed") === "true"));
      return;
    }
    if (event.target === search && event.key === "Enter" && rows.length) {
      event.preventDefault();
      if (!event.repeat) {
        if (rows.length === 1) rows[0].click();
        else view.focusItem(rows[0]);
      }
      return;
    }
    if (event.target === search && event.key === "ArrowDown" && rows.length) {
      event.preventDefault();
      view.focusItem(rows[0]);
      return;
    }
    const position = rows.indexOf(event.target);
    if (position === -1) return;
    const next = {
      ArrowDown: Math.min(position + 1, rows.length - 1),
      ArrowUp: position - 1, Home: 0, End: rows.length - 1,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    if (next < 0) view.focus("search");
    else view.focusItem(rows[next]);
  }, { capture: true });
  win.addEventListener("blur", () => { void demo.lock(); });
  win.addEventListener("focus", () => { demo.windowFocused(); });
  win.addEventListener("pagehide", () => { void demo.lock(); });
  doc.addEventListener("visibilitychange", () => {
    if (doc.hidden) void demo.lock();
    else demo.windowFocused();
  });
  win.setInterval(() => { demo.pulse(); }, 500);
  void demo.start();
}

if (typeof window !== "undefined") mount(window);
