## ADDED Requirements

### Requirement: Hosted native sample archive readback

After the ordinary offline sample checks, the Ubuntu desktop job SHALL run the locked fictional archive smoke in a separate private GNOME X11 session on a hosted runner.

#### Scenario: Confirmed archive and lock behavior

- **WHEN** the exact smoke executable verifies both selected note bodies, fresh session cleanup and native focus loss
- **THEN** the job accepts its exact two success lines and zero exit only if the same Shell remains available

#### Scenario: Skipped or interrupted archive

- **WHEN** the archive flow is skipped, the artifact is wrong, isolation fails, evidence is missing or ambiguous, the probe times out or the process fails
- **THEN** the required Ubuntu desktop check fails
