# G4 — World and content foundations

## Region data model

ash-data owns static region definitions independently of rendering and runtime entity handles.
A RegionDefinition contains a stable content ID, dimensions, tile size, a row-major tile grid,
a parallel collision grid, and typed spawn markers for players, enemies, and NPCs.

## Versioned region asset format

Region assets use UTF-8 JSON with a strict envelope:

- `format` must equal `ashenvale.region`.
- `version` is the schema version; the current supported version is 1.
- `region` contains the RegionDefinition payload.
- Tile IDs are serialized as unsigned integers; spawn kinds are `player`, `enemy`, or `npc`.
- Unknown fields are rejected so typos and unreviewed schema extensions do not silently pass.

Use `RegionAsset::from_json` to decode and validate, `RegionAsset::new` to wrap an in-memory
region, and `to_json_pretty` to produce source-control-friendly JSON. Validation runs both
when creating and decoding an asset. A format or schema version mismatch is rejected; do not
reinterpret an older asset as a newer schema. Future incompatible changes require an explicit
version increment and a deliberate migration tool or content conversion.

A starter fixture is stored at `assets/regions/starter-field.json`. This phase defines and tests
the format; runtime client/server loading and spawn instantiation are not yet wired.

## Validation contract

- Region width and height must be non-zero.
- Tile size must be non-zero.
- Tile count and collision flag count must each equal width × height.
- Spawn marker IDs must be unique within a region.
- Every spawn marker must lie inside the region bounds.
- tile_at and is_blocked return None for out-of-bounds coordinates.

The collision grid uses one boolean per tile: true blocks movement, false permits movement.
ash-core can install a validated RegionDefinition through World::set_region. The authoritative
simulation resolves X and Y movement separately, checks every crossed tile (preventing
high-velocity tunneling), and treats positions outside region bounds as solid. Collision is
point-based at the entity origin; entity radius/footprint remains future work. Enemy pursuit uses deterministic four-way breadth-first search around blocked tiles. Equal-length routes use a fixed neighbor order; unreachable targets cause the enemy to stop.
A failed region validation leaves the currently installed collision grid unchanged. `World::load_region_instance` returns a `RegionInstance` that owns only the handles created by that load. `World::unload_region` despawns those handles safely; generational handles prevent stale ownership from deleting later entities that reuse slots. The collision grid is cleared only when the unloaded instance is still the active region generation, so unloading an older instance cannot clear a newer region.

## Tests

Automated tests cover row-major tile and collision lookup, structural validation, JSON round-trip,
unsupported format/version rejection, strict unknown-field rejection, validation after decoding,
movement through open tiles, blocked-tile rejection including large displacement, axis-separated
wall sliding, solid region bounds, preserving the previous grid on invalid replacement, and
deterministic obstacle-aware pathfinding, and bounded per-IP handshake rate limiting.

## Runtime region bootstrap

`World::load_region` accepts a validated `RegionAsset`, installs its collision grid, and
instantiates one runtime entity per spawn marker at the center of its tile. The current bootstrap
mapping is deliberately minimal: player markers receive 100 health/faction 1, enemy markers
receive 45 health/faction 2, and NPC markers receive 100 health/faction 0. These are temporary
runtime defaults, not a persistent combat-balance contract. Returned entity handles preserve the
source spawn order.

The client embeds the starter JSON at compile time and initializes its player/enemy from authored
markers. The dedicated server reads the same asset from disk; an optional first command-line
argument overrides the default path. This verifies that both binaries consume the same format.
The server now additionally has a bounded TCP handshake transport and player-session admission; see the G5 networking notes in the architecture overview. The transport is not yet production-ready because TLS, distributed/edge abuse controls, and a production credential verifier remain outstanding. Runtime owners should use `load_region_instance` and later pass its returned instance to `unload_region`; the older `load_region` helper remains for callers that only need the ordered handles. Region generation tracking prevents an older unload from clearing the collision grid of a newer load.
