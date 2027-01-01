# G5 Security and Deployment Operations

This document records the deployment contract for the current multiplayer transport. It does not select an identity provider or claim that production authentication is implemented.

## Current implementation boundary

- `ash-server` exposes TCP and native-TLS listeners behind the same framed protocol.
- Both listeners require an injected `CredentialVerifier`. The repository currently provides the interface and test verifier only; it does not provide a production account/token provider.
- A verifier must validate credential signature, issuer, audience, expiry, and account-to-character ownership before returning `VerifiedIdentity`.
- Client-supplied account and character identifiers are not trusted. Admission uses only the identity returned by the verifier.
- TLS uses a PEM certificate chain and private key loaded by `load_tls_acceptor`. The private key must remain outside the repository and have restrictive filesystem permissions.
- TLS currently uses server authentication only (`with_no_client_auth`). Application credentials remain mandatory after the transport handshake.

## Existing transport limits

The current defaults and hard limits are implementation safeguards, not a substitute for deployment capacity planning:

| Control | Current value |
|---|---:|
| Maximum credential payload | 8 KiB |
| New TCP/TLS handshakes per source IP | 10 per 60-second sliding window |
| Tracked source IPs | 4,096 |
| Concurrent connections | 128 by default |
| Protocol handshake deadline | 10 seconds by default |
| Idle frame-read deadline | 45 seconds by default |
| Players per region | 16 |

The listener configuration can override connection and timeout defaults. The credential-size and rate-limiter limits are currently fixed in code.

## Required production integration

Before enabling a public listener, implement and test a concrete `CredentialVerifier` that:

1. Uses a documented token format and trusted key-discovery/rotation process.
2. Verifies cryptographic signature and an explicit algorithm allowlist.
3. Checks exact issuer and audience values; do not accept values supplied by the client as policy.
4. Enforces expiry and any required not-before/issued-at constraints with a defined clock-skew allowance.
5. Resolves the requested character from trusted account data and proves ownership server-side.
6. Fails closed on provider errors, unknown keys, malformed claims, revoked credentials (if supported), and unavailable account data.
7. Does not log raw credentials, bearer tokens, signing keys, or sensitive claims.
8. Has unit and integration tests for invalid signatures, wrong issuer/audience, expired tokens, unknown key IDs, character ownership violations, and provider outages.

Remote identity-provider I/O must not be added to the current synchronous `CredentialVerifier::verify` path without redesigning it as an asynchronous bounded operation. The current transport deliberately verifies credentials outside the shared region-directory lock.

## TLS provisioning and rotation

- Provision certificates through the deployment platform or a dedicated secret-management process.
- Keep certificate and private-key files outside the Git working tree. Restrict key ownership and permissions to the server process.
- Validate the full certificate chain, hostname/SAN, validity period, and key match before starting the listener.
- Monitor certificate expiry and alert before renewal is required.
- The current loader creates a TLS acceptor from files at startup; it does not implement hot reload. Until reload is implemented and tested, rotate certificates by validating the replacement files and performing a controlled server restart.
- Never commit PEM private keys, credentials, production tokens, or real production endpoints.

## Enablement gate

Production networking remains disabled until all of the following are true:

- [ ] A production credential provider is selected and its trust configuration is documented.
- [ ] The production verifier implements every validation requirement above.
- [ ] TLS certificate provisioning, filesystem permissions, expiry monitoring, and restart-based rotation are operational.
- [ ] Secrets are injected by the deployment environment, not hard-coded or committed.
- [ ] Tests cover authentication failures, account/character ownership, TLS startup failures, rate limits, connection limits, and disconnect cleanup.
- [ ] The deployment has bounded logging, health monitoring, and an incident/revocation procedure.
- [ ] A staging environment has passed end-to-end Android client authentication and reconnect tests.

Do not enable an internet-facing listener by substituting a permissive or test verifier. If the identity provider or deployment secret mechanism is not yet chosen, keep the listener disabled and leave that decision explicit.
