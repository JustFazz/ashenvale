# G4 — World and content foundations

## Initial data model

ash-data owns static region definitions independently of rendering and runtime entity handles.
A RegionDefinition contains a stable content ID, dimensions, tile size, a row-major tile grid,
and typed spawn markers for players, enemies, and NPCs.

## Validation contract

- Region width and height must be non-zero.
- Tile size must be non-zero.
- Tile count must equal width × height.
- Spawn marker IDs must be unique within a region.
- Every spawn marker must lie inside the region bounds.
- tile_at returns None for out-of-bounds coordinates.

The model is intentionally independent of serialization format. Versioned asset loading,
content catalogs, collision metadata, NPC behavior, item definitions, and progression are
subsequent G4 work. Region definitions are data contracts only; they are not yet loaded by
the client or server.

## Tests

Automated tests cover valid row-major lookup, tile-count mismatch, duplicate spawn IDs,
and out-of-bounds spawn markers.
