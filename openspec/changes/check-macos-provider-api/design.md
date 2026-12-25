## Context

Apple documents [ASCredentialProviderViewController](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller) as the extension superclass. Use this SDK spelling in the probe. The imported architecture remains historical and unchanged. The check targets macOS 15 to include [conditional registration](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller/performwithoutuserinteractionifpossible(passkeyregistration:)) and the explicit registration request kind. This target makes no change to the desktop app minimum.

## Decisions

Typecheck the subclass with Swift 6, application extension restrictions and warnings as errors. Never instantiate it. Compile a separate executable containing the policy and checks without the subclass. Only this second build defines the synthetic session switch. No signing identity is selected. Use a temporary directory for compiler modules and the test executable.

Route registration callbacks only for the registration kind and selected credentials only for the assertion kind. Recognize a passkey list by its parameter-bearing overload. Treat plain lists, one-time code lists and mismatches as unsupported. Do not inspect identities, challenges, service identifiers or credential contents. Every handled callback ends in one [cancellation](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderextensioncontext/cancelrequest(witherror:)) with a generic extension failure and no additional data. A generic failure avoids claiming user cancellation, requesting further interaction or suggesting a stored identity exists.

The main actor serializes policy changes. A synthetic session can hold one pending ticket. Object identity prevents replay, cross-owner completion and reuse after lock or replacement, including delayed work that arrives after a new session begins. A current ticket can only reach a probe refusal. Authorization is absent in the controller build.

## Limits

This tests method signatures and synthetic policy transitions separately. It cannot establish OS dispatch, lock notification delivery, user verification, authenticated host communication, attestation, assertion validity or service acceptance. Shipping remains gated on separate review and controlled tests of extension registration, lifecycle, host isolation and sign-in. No usable passkey is generated or imported here.
