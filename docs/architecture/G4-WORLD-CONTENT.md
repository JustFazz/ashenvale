# G4 — World and content foundations

## Region data model

ash-data owns static region definitions independently of rendering and runtime entity handles.
A RegionDefinition contains a stable content ID, dimensions, tile size, a row-major tile grid,
a parallel collision grid, and typed spawn markers for players, enemies, and NPCs.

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
A failed region validation leaves the currently installed collision grid unchanged.

The model is intentionally independent of serialization format. Versioned asset loading,
content catalogs, richer collision shapes, NPC behavior, item definitions, and progression
are subsequent G4 work. Region definitions are not yet loaded from external files by client
or server.

## Tests

Automated tests cover row-major tile and collision lookup, structural validation, movement
through open tiles, blocked-tile rejection including large displacement, axis-separated
wall sliding, solid region bounds, preserving the previous grid on invalid replacement, and deterministic obstacle-aware pathfinding.
