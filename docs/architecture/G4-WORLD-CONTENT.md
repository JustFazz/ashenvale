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
This is static region metadata only; runtime movement and pathfinding do not yet consume it.
The model is intentionally independent of serialization format. Versioned asset loading,
content catalogs, richer collision shapes, NPC behavior, item definitions, and progression
are subsequent G4 work. Region definitions are not yet loaded by the client or server.

## Tests

Automated tests cover row-major tile and collision lookup, tile/collision count mismatch,
duplicate spawn IDs, and out-of-bounds spawn markers.
