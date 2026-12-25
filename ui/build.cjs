const { copyFileSync } = require('node:fs');

// Copy only the shared artwork. The locked shell must never ship demo code.
for (const name of ['index.html', 'shell.css']) {
  copyFileSync('ui/' + name, 'dist/' + name);
}
for (const name of ['deephatch-icon.png', 'coast.webp']) {
  copyFileSync('dev/native-demo/' + name, 'dist/' + name);
}
