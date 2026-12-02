Generate 13 modular 3D pointy-top hexagonal terrain tiles in .glb format representing all rotational equivalence classes of edge-to-edge rivers:

Geometry & Scale Constraints (Strict):
- Orientation: Pointy-top hexagon centered at (0, 0, 0) in Y-up coordinates, with top/bottom vertices along ±Z and flat edges along ±X.
- Ensure all 13 variants share an identical edge cross-section and water level across every active river side and a consistent ground height along inactive sides and hex corners so any rotation stitches seamlessly with neighboring tiles.
- Add natural interior variation: organic curved river channels connecting the active edges, muddy sloped riverbanks, shallow water, and mangrove trees/roots.
- Run Ulam to export all 13 `.glb` files into `mangrove/` and verify they generate cleanly.

Modular Compilation:
- Place shared terrain, river profile, mangrove foliage, and material helpers in a common module (e.g. `common.ulam`) and keep each tile in a small entrypoint file that defines `main(seed: int) -> Surface`.
