## ADDED Requirements

### Requirement: AX01 Complete operation

All supported journeys SHALL meet applicable WCAG 2.2 A and AA criteria interpreted with WCAG2ICT, including keyboard access, visible unobscured focus and alternatives to dragging.

#### Scenario: Pointer unavailable

- **WHEN** a user navigates from unlock through search, inspection, copy and lock by keyboard
- **THEN** each action is reachable without timing or traps and the focus indicator remains visible

### Requirement: AX02 Perception

Text SHALL meet 4.5:1 contrast or 3:1 for large text and essential graphical cues SHALL meet 3:1. Primary standalone targets SHALL measure at least 44 by 44 CSS px.

#### Scenario: High contrast

- **WHEN** forced colors suppress decorative fills
- **THEN** focus, errors, active filters and selection remain distinguishable without hue

### Requirement: AX03 Reflow

The UI SHALL accommodate 200% text, WCAG text spacing and 320 CSS px width without clipping, overlap, lost actions or two-axis scrolling.

#### Scenario: Long translation

- **WHEN** labels expand by 60 percent at narrow width
- **THEN** actions wrap, content remains readable and keyboard focus scrolls fully into view

### Requirement: AX04 Accessible semantics

Controls SHALL expose localized names, roles and state. Errors SHALL be associated with inputs. Status updates SHALL avoid secret content.

#### Scenario: Screen reader

- **WHEN** a user searches, copies and waits for expiry
- **THEN** settled result count and meaningful outcome are announced once each without reading a password or counting seconds aloud

#### Scenario: Inspect a fictional sample by keyboard

- **WHEN** focus reaches the sample detail Reveal, Cancel reveal or Hide button
- **THEN** its description references the visible selected title and, only for duplicate titles in the results, the visible sample ID
- **AND** changing selection or locking clears the previous context without a live announcement
- **AND** local Vaultwarden items and concealed fields supply no such description

### Requirement: AX05 Authentication

Sign-in SHALL allow paste, accessible assistance and a supported route without unsupported cognitive tests.

#### Scenario: Assisted entry

- **WHEN** a person uses paste or assistive input in a qualified sign-in flow
- **THEN** the full value is accepted without forced transcription or recall puzzles

### Requirement: IX01 Locale coverage

The client SHALL externalize user-facing strings, format counts and dates by locale and keep language selection reachable before authentication.

#### Scenario: Missing locale

- **WHEN** a requested language is absent
- **THEN** a supported fallback is readable with correct language metadata and an accessible language selector

### Requirement: IX02 Direction and input

The client SHALL handle RTL layout, mixed-direction text, IME entry and keyboard mappings without changing stored values.

#### Scenario: Mixed direction

- **WHEN** a user opens an Arabic title with a Latin hostname
- **THEN** logical navigation mirrors, the full domain is isolated and copied content is unchanged

#### Scenario: Composition

- **WHEN** Enter accepts an IME candidate
- **THEN** the application performs no item or form action for that keystroke


### Requirement: AX06 Brand and state

The client SHALL use the supplied deephatch icon and lowercase wordmark independently of session state. Primary gold actions SHALL use navy labels and an identifiable boundary on light surfaces. Status SHALL remain understandable without decoration or color.

#### Scenario: Forced colors and right-to-left layout

- **WHEN** forced colors are active in an Arabic locale
- **THEN** the unmirrored brand is named once, Lock remains identifiable and the session state is available as localized text

#### Scenario: Keyboard focus on a light surface

- **WHEN** a gold primary action receives keyboard focus
- **THEN** navy text and a navy boundary remain visible inside a separate teal focus outline with a clear gap


### Requirement: AX07 Personal display preferences

Both desktop views SHALL allow explicit light and dark modes, adjustable text and control scale, and compact or comfortable spacing. The application SHALL preserve system zoom and reflow as available space changes.

#### Scenario: Change the appearance during retrieval

- **WHEN** a user chooses Light or Dark while inspecting an item
- **THEN** the current query and selected item remain available and both views honor the chosen theme

#### Scenario: Increase size independently

- **WHEN** a user selects 150 percent size with compact spacing
- **THEN** fields stack without removing named actions and the spacing preference remains compact
