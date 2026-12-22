# Synthetic vault browser

From the repository root, generate a standalone HTML file with Python 3. Choose a fresh output path.

```sh
rtk python3 -B dev/vault-browser/build_demo.py /tmp/deephatch-vault-demo.html
```

Open that file in a browser. Choose **Sample items** and activate **Open demo vault**. Use Tab to reach search and each result, Enter to open an item, and **Back to selected item** to resume browsing. The two entries named **Shared title** have distinct fixture labels. The search matches titles, item types, and fixture IDs. **Empty vault** and **Load failure** let you exercise those states without changing the manifest.

Secure Note contents start hidden every time an item opens. **Lock demo** clears the search, list, and detail immediately. The generated file contains the public synthetic fixture, so use the demo only with the checked-in dataset. It runs directly from the local file with no server, account, or network connection.

To run the keyboard regression test, use a local Playwright installation with its Chromium browser already installed.

```sh
rtk node --test dev/vault-browser/browser.test.cjs
```

Set `PLAYWRIGHT_MODULE` to the absolute path to the Playwright module if it is installed outside the repository. The test generates and removes its own temporary HTML file.
