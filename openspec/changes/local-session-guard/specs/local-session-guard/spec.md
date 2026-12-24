## ADDED Requirements

### Requirement: Native local inactivity limit

The local development client SHALL expire the active session after five minutes without a successful search, selection or reveal, disclose the limit before unlock and announce expiry in the locked view. The smoke harness MAY shorten the deadline to four seconds.

#### Scenario: Reading without further commands

- **WHEN** a revealed note stays visible through the deadline
- **THEN** the native owner revokes its permit before accepting further reads and the renderer clears the note and announces expiry on notification

#### Scenario: New session

- **WHEN** a new unlock follows expiry
- **THEN** the replacement session has an independent deadline and rejects prior tokens

### Requirement: Bounded local sign-in

The native client SHALL deny publication after 30 seconds, loss of window focus or observed Mac app inactivity and SHALL keep a canceled worker from overlapping another attempt.

#### Scenario: Late response

- **WHEN** the pending worker finishes after timeout or observed deactivation
- **THEN** its collection is discarded and another unlock can begin only after the worker returns

#### Scenario: Mac app activation

- **WHEN** the app is observed inactive or hidden while the window still appears focused
- **THEN** the current session or pending attempt loses authority without treating display sleep as proof of Lock Screen
