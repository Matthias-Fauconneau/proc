Generate 13 modular 3D pointy-top hexagonal terrain tiles in .glb format representing all rotational equivalence classes of edge-to-edge rivers:

Geometry & Scale Constraints (Strict):
- Orientation: Pointy-top hexagon centered at (0, 0, 0) in Y-up coordinates, with top/bottom vertices along ±Z and flat edges along ±X.
- Dimensions: Flat-to-flat width along X = 1.0 (X ∈ [-0.5, 0.5]), tip-to-tip height along Z = 1.1547 (2 / sqrt(3)), vertical height Y ∈ [0.0, 1.0].
- Seamless Edge Profile: Every active river exit must cross the exact midpoint of its hex side at a uniform width of 0.28 units, with water surface flat at Y = 0.02 and sloped muddy mangrove banks rising smoothly to Y = 0.12 at the edge corners so adjacent tiles stitch seamlessly when rotated in 60° increments.
- Edge Indexing (Clockwise from East): 0=E (+X), 1=SE, 2=SW, 3=W (-X), 4=NW, 5=NE.

Generate these 13 .glb files:
- river_01_end.glb (active edge: E)
- river_02_straight.glb (active edges: E, W)
- river_03_bend120.glb (active edges: E, SW)
- river_04_bend60.glb (active edges: E, SE)
- river_05_y_fork.glb (active edges: E, SW, NW)
- river_06_t_right.glb (active edges: E, SE, W)
- river_07_t_left.glb (active edges: E, SW, W)
- river_08_fan3.glb (active edges: E, SE, SW)
- river_09_cross_x.glb (active edges: E, SE, W, NW)
- river_10_cross_asym.glb (active edges: E, SE, SW, NW)
- river_11_basin4.glb (active edges: E, SE, SW, W)
- river_12_junction5.glb (active edges: E, SE, SW, W, NW)
- river_13_open6.glb (active edges: E, SE, SW, W, NW, NE)
