# Firebase Authentication Server Contract

Status: provider selected; implementation is staged behind the account/character ownership boundary.

## Decision

Ashenvale uses Firebase Authentication as its player identity provider. Android clients authenticate with the Firebase client SDK and send the resulting Firebase ID token to the game server over the existing TLS transport. The server must never trust client-supplied account or character identifiers.

The Firebase project ID is deployment configuration, not a client-controlled value. No project ID, API key, service-account credential, signing key, or production token is committed to this repository.

## Token verification requirements

A production verifier must validate Firebase Secure Token ID tokens using Google's published Secure Token signing certificates/JWKS and a maintained cache that honors the response cache lifetime. It must:

- Accept only an explicit allowlist of asymmetric signing algorithms supported by Firebase; reject none, symmetric algorithms, and algorithm/key mismatches.
- Resolve the token's kid against the current trusted Google Secure Token certificate set. Unknown key IDs trigger a bounded refresh, then fail closed.
- Validate iss = https://securetoken.google.com/<project-id>, and aud = <project-id>.
- Require a non-empty sub Firebase UID (maximum 128 characters), and validate exp, iat, and auth_time as numeric dates with sensible clock-skew handling. Reject expired tokens and tokens issued in the future beyond the configured skew.
- Reject malformed, oversized, or structurally unexpected tokens. Never log bearer tokens, decoded token payloads, or private key material.
- Treat revocation and disabled-user checks as a separate policy: Firebase ID-token signature validation alone does not provide immediate revocation detection. If immediate revocation enforcement is required, the verifier must consult a trusted revocation/user-state source with bounded timeouts and fail closed.

## Identity and character ownership

The Firebase UID is the external identity. It must be mapped server-side to an Ashenvale account ID, and the requested character must be resolved through an authoritative account-character ownership store. Neither mapping may be accepted from an untrusted client claim.

The current server boundary returns both AccountId and CharacterId in VerifiedIdentity, but the repository does not yet contain a persistent account registry, character ownership repository, or production data-store adapter. The implementation must therefore introduce an explicit, testable resolver interface and must not invent an identity-to-character mapping or treat Firebase UID as a numeric game ID.

Unknown Firebase UIDs, missing accounts, unowned characters, disabled accounts, and unavailable ownership storage must all fail closed. Ownership lookup must happen before VerifiedIdentity is constructed and before session admission.

## Runtime and key lifecycle

- Load project ID and trusted certificate configuration from deployment-managed configuration.
- Fetch certificates only from Google's documented Secure Token certificate endpoint over validated HTTPS; do not accept arbitrary key URLs from token headers.
- Cache certificates according to upstream cache directives and refresh on key rotation. Bound response size, connection time, and refresh frequency.
- Keep verification local and bounded on the handshake path. Do not hold the shared session-directory lock during token verification or ownership lookup.
- Define an explicit outage policy. Expired/unavailable key material must not cause signature checks to be skipped or downgrade to permissive verification.
- Keep service-account credentials out of the game server unless a separately justified Admin SDK operation requires them. Public certificate verification itself does not require a service-account private key.

## Acceptance tests

The implementation must cover valid tokens and rejection of: invalid signatures, unknown key IDs after refresh, wrong issuer, wrong audience, expired tokens, future-issued tokens outside clock skew, missing/empty UID, malformed date claims, disallowed algorithms, oversized tokens, unknown Firebase users, unowned characters, disabled accounts, and ownership-store failures. Tests must use generated test keys and fixture claims, never production credentials.

## Enablement gate

Firebase selection does not enable public networking. The public listener remains disabled until:
1. The Firebase project ID and deployment certificate-refresh configuration are supplied outside source control.
2. A persistent account registry and authoritative character ownership adapter exist.
3. Revocation/disabled-user policy is explicitly selected and implemented.
4. Verifier and ownership tests pass in CI.
5. TLS certificate provisioning and deployment checks pass.

Until then, Firebase authentication remains an implementation target, not a production-ready verifier.