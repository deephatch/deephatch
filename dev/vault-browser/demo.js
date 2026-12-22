"use strict";

const byId = id => document.getElementById(id);
const entry = byId("entry");
const scenario = byId("scenario");
const open = byId("open");
const loading = byId("loading");
const error = byId("load-error");
const workspace = byId("workspace");
const search = byId("search");
const list = byId("items");
const detailHeading = byId("detail-heading");
const itemType = byId("item-type");
const itemContext = byId("item-context");
const note = byId("note");
const noteBody = byId("note-body");
const toggle = byId("toggle");
const back = byId("back");
const actions = byId("actions");
const lock = byId("lock");

const kindNames = {
  secure_note: "Secure note",
  card: "Card",
  identity: "Identity",
};

let items = [];
let selectedId = null;
let revealed = false;
let loadTimer;

function renderNote(item) {
  const isNote = item?.kind === "secure_note";
  note.hidden = !isNote;
  noteBody.textContent = isNote ? (revealed ? item.notes : "Note contents hidden.") : "";
  toggle.textContent = revealed ? "Hide note contents" : "Show note contents";
  toggle.setAttribute("aria-expanded", String(revealed));
}

function selectItem(item, duplicateLabel = "") {
  selectedId = item?.id ?? null;
  revealed = false;
  const kind = kindNames[item?.kind] ?? "Unsupported type";
  itemType.textContent = item ? kind + duplicateLabel : "";
  detailHeading.textContent = item?.title ?? "Item details";
  if (!item) {
    itemContext.textContent = "Select an item to see its details.";
  } else {
    itemContext.textContent = item.kind === "secure_note"
      ? ""
      : kind + " details are unavailable in this demo.";
  }
  back.hidden = !item;
  renderNote(item);
}

function renderList() {
  const normalize = value => value.normalize("NFC").toLowerCase();
  const query = normalize(search.value.trim());
  const matches = items.filter(item => [
    item.title, kindNames[item.kind] ?? "Unsupported type", item.id,
  ].some(value => normalize(value).includes(query)));

  if (!matches.some(item => item.id === selectedId)) selectItem(null);
  const titleCounts = new Map();
  for (const { title } of items) {
    titleCounts.set(title, (titleCounts.get(title) ?? 0) + 1);
  }

  const rows = matches.map(item => {
    const row = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    const title = document.createElement("span");
    title.textContent = item.title;
    const metadata = document.createElement("span");
    metadata.className = "item-type";
    const duplicateLabel = titleCounts.get(item.title) > 1
      ? " · " + item.id.slice(item.id.lastIndexOf("-") + 1)
      : "";
    metadata.textContent = (kindNames[item.kind] ?? "Unsupported type") + duplicateLabel;
    button.append(title, metadata);
    if (item.id === selectedId) button.setAttribute("aria-current", "true");
    button.addEventListener("click", () => {
      list.querySelector("[aria-current]")?.removeAttribute("aria-current");
      button.setAttribute("aria-current", "true");
      selectItem(item, duplicateLabel);
      detailHeading.focus();
    });
    row.append(button);
    return row;
  });

  list.replaceChildren(...rows);
  byId("list-status").textContent = items.length === 0
    ? "This demo vault is empty."
    : matches.length === 0
      ? "No matching items."
      : matches.length + (matches.length === 1 ? " item" : " items");
}

function clearWorkspace() {
  items = [];
  search.value = "";
  list.replaceChildren();
  byId("list-status").textContent = "";
  selectItem(null);
}

function showLocked(message = "") {
  clearTimeout(loadTimer);
  clearWorkspace();
  workspace.hidden = true;
  loading.hidden = true;
  actions.hidden = true;
  entry.hidden = false;
  open.focus();
  error.textContent = message;
}

function finishLoading(selection) {
  try {
    if (selection === "error") {
      showLocked("Couldn’t load the demo vault.");
      return;
    }
    items = selection === "empty" ? [] : JSON.parse(byId("fixture").textContent);
  } catch {
    showLocked("Couldn’t load the demo vault.");
    return;
  }
  renderList();
  byId("search-field").hidden = items.length === 0;
  byId("detail").hidden = items.length === 0;
  loading.hidden = true;
  workspace.hidden = false;
  (items.length ? search : lock).focus();
}

open.addEventListener("click", () => {
  const selection = scenario.value;
  error.textContent = "";
  entry.hidden = true;
  loading.hidden = false;
  actions.hidden = false;
  byId("loading-heading").focus();
  loadTimer = setTimeout(() => finishLoading(selection), 300);
});

lock.addEventListener("click", () => showLocked());
search.addEventListener("input", renderList);
toggle.addEventListener("click", () => {
  const item = items.find(item => item.id === selectedId);
  if (item?.kind !== "secure_note") return;
  revealed = !revealed;
  renderNote(item);
});
back.addEventListener("click", () => {
  (list.querySelector("[aria-current]") ?? search).focus();
});
