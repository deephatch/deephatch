const preview = document.getElementById("locked-preview");
if (preview instanceof HTMLElement) {
  // Presentation only. The native host owns session state and exposes no unlock command.
  preview.dataset.shell = "locked";
}
