## ADDED Requirements

### Requirement: Hosted GNOME Shell smoke

The Ubuntu desktop workflow SHALL run the packaged shell smoke under GNOME Shell on an isolated X11 display and session bus without relaxing IPC, navigation or sandbox policy.

#### Scenario: GNOME Shell manages the preview

- **WHEN** the launched Shell owns the session bus name and manages the display
- **THEN** the existing locked WebView assertions must pass and the Shell must still own the name and manage the display afterward

#### Scenario: Shell unavailable

- **WHEN** Shell exits early, fails readiness or loses its identity during the smoke
- **THEN** the desktop job fails even if the separate bare X11 preview passed
