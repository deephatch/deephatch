const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '../src-tauri/src/shell_smoke.js'), 'utf8');
const target = 'https://deephatch-shell-test.invalid/denied';

function fixture({ ready = true, hasForm = false, invoke } = {}) {
  const preview = { dataset: ready ? { shell: 'locked' } : {} };
  const commands = [];
  const navigations = [];
  const observers = new Set();
  const timers = new Map();
  const document = {
    title: 'DeepHatch',
    getElementById: (id) => id === 'locked-preview' ? preview : null,
    querySelector: (selector) => {
      if (selector === 'h1') return { textContent: 'Vault locked' };
      if (selector === 'form, input') return hasForm ? {} : null;
      throw new Error('Unexpected selector');
    },
  };
  const window = {
    __TAURI_INTERNALS__: {
      invoke(command) {
        commands.push(command);
        return invoke ? invoke(command) : Promise.reject(new Error('Denied'));
      },
    },
    location: { assign: (url) => navigations.push(url) },
  };
  class MutationObserver {
    constructor(callback) { this.callback = callback; }
    observe(node, options) {
      assert.equal(node, document);
      assert.equal(options.attributes, true);
      assert.equal(options.subtree, true);
      observers.add(this);
    }
    disconnect() { observers.delete(this); }
  }
  const probe = vm.runInNewContext(`(${source})`, {
    document,
    window,
    MutationObserver,
    setTimeout(callback, delay) {
      assert.ok(delay > 0 && delay <= 5000);
      const id = Symbol();
      timers.set(id, callback);
      return id;
    },
    clearTimeout: (id) => timers.delete(id),
  });
  return {
    document, commands, navigations, timers, observers,
    start: () => probe(target),
    ready() {
      preview.dataset.shell = 'locked';
      for (const observer of observers) observer.callback();
    },
    expire() {
      for (const callback of timers.values()) callback();
    },
  };
}

function assertNoPendingWatchers(s) {
  assert.equal(s.timers.size, 0);
  assert.equal(s.observers.size, 0);
}

test('a late frontend marker starts IPC and navigation checks only after readiness', async () => {
  const s = fixture({ ready: false });
  const result = s.start();
  assert.deepEqual(s.commands, []);
  assert.deepEqual(s.navigations, []);
  s.ready();
  await result;
  assert.deepEqual(s.commands, ['deephatch_unlock', 'plugin:window|close']);
  assert.deepEqual(s.navigations, [target]);
  assertNoPendingWatchers(s);
});

test('a missing marker expires without sending IPC or attempting navigation', async () => {
  const s = fixture({ ready: false });
  const result = s.start();
  s.expire();
  await result;
  assert.equal(s.document.title, 'DeepHatch smoke: UI readiness timed out');
  assert.deepEqual(s.commands, []);
  assert.deepEqual(s.navigations, []);
  assertNoPendingWatchers(s);
});

test('credential input still prevents the smoke probe from reaching IPC', async () => {
  const s = fixture({ hasForm: true });
  await s.start();
  assert.equal(s.document.title, 'DeepHatch smoke: locked UI assertions failed');
  assert.deepEqual(s.commands, []);
  assert.deepEqual(s.navigations, []);
  assertNoPendingWatchers(s);
});

test('an unexpectedly allowed native command never reaches the navigation check', async () => {
  const s = fixture({ invoke: (command) => command === 'deephatch_unlock'
    ? Promise.reject(new Error('Denied')) : Promise.resolve(null) });
  await s.start();
  assert.equal(s.document.title, 'DeepHatch smoke: IPC unexpectedly succeeded');
  assert.deepEqual(s.commands, ['deephatch_unlock', 'plugin:window|close']);
  assert.deepEqual(s.navigations, []);
});

test('a synchronous IPC error is not counted as a native denial', async () => {
  const s = fixture({ invoke: () => { throw new Error('Invalid call'); } });
  await s.start();
  assert.equal(s.document.title, 'DeepHatch smoke: IPC probe could not run');
  assert.deepEqual(s.navigations, []);
});
