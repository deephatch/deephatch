## ADDED Requirements

### Requirement: Serialize native local host publication with revocation

The local host SHALL process classified session lock, system suspend and every resume under the same owner mutex as unlock publication. It SHALL invalidate the current generation and clear native session access before scheduling renderer notification.

#### Scenario: An unlock finishes after revocation

- **WHEN** a locking event arrives before an outstanding unlock publishes
- **THEN** the old worker keeps its slot until it finishes and its result cannot open the vault

#### Scenario: A reply holds the owner

- **WHEN** an unlock publishes before a locking event can acquire the owner
- **THEN** processing the event cancels the published permit and rejects queued commands from that generation even after a subsequent unlock

#### Scenario: Display sleep without a locking event

- **WHEN** the host processes display sleep alone
- **THEN** it preserves pending unlock authority, active access and the idle deadline
