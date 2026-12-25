# Desktop design implementation

The December 25 design handoff targets the abba65a baseline. The standalone HTML and the copy in the prototype archive matched byte for byte. This change applies the visual system to the existing frontends. The proposal and verification plan cover a wider product roadmap. The change remains open.

## Frontend boundaries

| Surface | Available here | Remains outside this change |
| --- | --- | --- |
| Default desktop | Locked preview, system appearance, local artwork | Credential entry, sample unlock, IPC and server requests |
| Native sample | Synthetic unlock, title search, category filters, expanded row, supported sample actions and Quick Access | Permanent changes, system clipboard and general account access |
| Local Vaultwarden development client | Shared presentation with the existing restricted sign-in and read-only title search | Sample creation, account selection and live editing |
| Optional sample builds | Existing import preview or sample code functions when compiled in | Real exports, secret imports and arbitrary OTP seeds |

The in-window shortcut is separate from optional Mac global registration. The native owner decides which commands are available. The renderer clears protected detail on lock, including when the display dialog is open. A theme change does not grant additional access. Duplicate rows retain the available item identifiers. No host, account, favorite, sync, copy or trash status is invented to fill the layout.

## Artwork and reproducibility

The supplied brand board and the JPEG embedded in the prototype SVG matched. The packaged PNG is the 380 × 380 emblem viewport at (241, 428) from that board. Rounded corners follow the supplied clipping radius of 82 units. This avoids shipping the full board and its unrelated text. The wordmark is live lowercase text. The supplied decorative lighthouse WebP is unchanged. Both files live in dev/native-demo and the locked frontend build copies them locally. The only content policy addition permits same-origin images. Remote artwork, embedded scripts and external fonts are unnecessary.

The reference token checker measures nominated color combinations. Run it with `python3 -B openspec/changes/design-accessible-desktop/check-tokens.py`. Its output is separate from rendered accessibility testing. The English message catalog describes proposed copy. Translation coverage, native icon masters, physical assistive technology checks, operating system transitions and the participant study in verification.md remain open.
