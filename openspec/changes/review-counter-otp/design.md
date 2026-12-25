## Context

The [Key URI format](https://github.com/google/google-authenticator/wiki/Key-Uri-Format) distinguishes HOTP from TOTP by the URI type. [RFC 4226 section 7.4](https://www.rfc-editor.org/rfc/rfc4226#section-7.4) explains why the token and verification service can lose synchronization.

## Goals / Non-Goals

Flag explicit counter-based indicators without deciding whether a credential works. Keep credential handling, enrollment and counter operations outside the review.

## Decisions

Inspect only string values under the existing section markers `totp` and `otp`. Recognize an ASCII case-insensitive `otpauth://hotp` after trimming outer whitespace. Require the end of the string or a path, query or fragment boundary. A truncated or invalid URI can still require review. Skip labels, parameters, nested objects, free text and unrelated values. A counter parameter by itself cannot establish HOTP.

The bounded JSON visitor returns a boolean. Preserve the generic OTP warning and add a counter-specific finding once per affected field, regardless of duplicate or mixed markers. Leave the separate ambiguity check unchanged. Expose only counts and fixed guidance. Keep HOTP unsupported until a future design preserves the authoritative counter and verifies safe synchronization with the service. Recommend re-enrollment when continuity cannot be verified.

## Risks / Trade-offs

Absent markers cannot rule out counter-based credentials. The general OTP guide always includes the limitation. No finding can authorize import or use.
