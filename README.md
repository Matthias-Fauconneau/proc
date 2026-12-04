<table>
  <tr>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/european_beech.png" alt="european_beech" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/crab.png" alt="crab" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/protein.png" alt="protein" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/mangrove_hex_tile.png" alt="mangrove_hex_tile" /></td>
  </tr>
  <tr>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/forest.png" alt="forest" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/snake.png" alt="snake" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/turtle.png" alt="turtle" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/train.png" alt="train" /></td>
  </tr>
  <tr>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/anemone.png" alt="anemone" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/pagoda.png" alt="pagoda" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/orrery.png" alt="orrery" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/jellyfish.png" alt="jellyfish" /></td>
  </tr>
  <tr>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/beetle.png" alt="beetle" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/violin.png" alt="violin" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/spacecraft.png" alt="spacecraft" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/lighthouse.png" alt="lighthouse" /></td>
  </tr>
  <tr>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/dna.png" alt="dna" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/steinway_piano.png" alt="steinway_piano" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/nautilus.png" alt="nautilus" /></td>
    <td><img src="https://raw.githubusercontent.com/Matthias-Fauconneau/gh-assets/master/ulam/windmill.png" alt="windmill" /></td>
  </tr>
</table>

# μλ 

`µλ` (`ulam`) is a declarative procedural geometry DSL and compiler in Rust that enforces strict lexical isolation with first-class closures, pure structural typing, and deterministic sampling to synthesize parametric surfaces directly into binary GLB assets.

Built with [Chumsky](https://github.com/zesterer/chumsky) parser combinators and [Ariadne](https://github.com/zesterer/ariadne) diagnostics, which enforces strict lexical isolation with first-class closures, pure structural typing, and deterministic geometry pipelines for reproducible geometric builds.

---

## Features

- **Pure Structural Record Typing:** Transparent type aliases (`type Vec3 = ( x: float, y: float, z: float )`) with zero runtime overhead and canonical alphabetical key resolution. No nominal struct boilerplate.
- **Direct Binary GLB Emission:** Compiles parametric surfaces directly into binary glTF 2.0 assets with double-sided PBR materials and vertex attributes (`POSITION`, `NORMAL`, `COLOR_0`).
- **Deterministic Procedural Math:** Stateless spatial hashing (`rand(seed: int, x: int, y: int, z: int) -> float`) ensures exact byte-level mesh reproducibility across platforms.
- **Strict Lexical Scoping:** Cactus stack environment with zero-allocation child frames (`enter_scope()`) preventing variable leaks between sweeps, loops, and pipeline stages.
- **Rich Multi-Span Diagnostics:** Ariadne-powered error reporting with dual spans, Levenshtein typo candidate suggestions, and cycle tracing for recursive type aliases.
- **Pipeline Syntax:** Native support for scalar pipelines (`|>`) and collection mapping (`|>>`).
- **Ergonomic Declarations:** Concise top-level `let` bindings, expression-bodied functions, default parameters, and named or positional call arguments.

---

## Language Overview

### Types & Record Aliases
Records are anonymous, open, and purely structural. Fields are sorted canonically during parsing and type registration:

```ulam
type Vec3   = ( x: float, y: float, z: float );
type Color  = ( r: float, g: float, b: float );
type Vertex = ( position: Vec3, color: Color );
```

### Deterministic PRNG
Stateful entropy sources like system random are disabled. Procedural variations rely on stateless integer coordinate hashing:

```ulam
fn varied_frame(curve: Spline, i: int, seed: int = 1337) -> Frame {
    // rand produces identical float values in [0.0, 1.0) on every build
    t = i / 8.0;
    f = eval_frame(curve, t);
    s = 0.8 + rand(seed, i, 0, 0) * 0.4;
    (
        position: f.position,
        tangent: f.tangent,
        normal: f.normal,
        binormal: f.binormal,
        scale: (x: s, y: s, z: s),
    )
}
```

---

## Architecture

```
                    Source Code (.ulam)
                             │
                             ▼
              ┌─────────────────────────────┐
              │      Chumsky Parser         │  <-- Zero-copy borrowed strings (&'t str)
              └──────────────┬──────────────┘
                             │ AST
                             ▼
              ┌─────────────────────────────┐
              │     Two-Pass Evaluator      │
              │  - Pass 1: Hoist Aliases    │  <-- Cycle detection & canonical sorting
              │  - Pass 2: Cactus Stack Env │  <-- Strict lexical isolation
              └──────────────┬──────────────┘
                             │ Intermediate Value (Kernel Geometry)
                             ▼
              ┌─────────────────────────────┐
              │      GLB Binary Emitter     │  <-- POSITION (Vec3), COLOR_0 (Vec3)
              └──────────────┬──────────────┘
                             │
                             ▼
                    Output Asset (.glb)
```

---

## Diagnostic Engine

Diagnostics are emitted via Ariadne. Errors highlight the site of declaration alongside the site of failure with contextual suggestions:

```text
Error[E0115]: Function `leaf_vertex` returned value of unexpected type
   ╭─[examples/leaf.ulam:88:31]
   │
 88 │ fn leaf_vertex(u: float) -> Vertex {
    │                             ────── expected `Vertex` due to this return type annotation
 89 │     ( position: ( x: 0.0, y: u ) )
    │     ────────────────────────────── this expression produces `( position: ( x: float, y: float ) )`
────╯
```

---

## Installation & CLI Usage

### Prerequisites
- [Rust toolchain](https://rustup.rs/)

### Run a Script to GLB
```fish
git clone https://github.com/Matthias-Fauconneau/ulam.git
cd ulam
cargo run --release -- examples/triptych.ulam examples/triptych.glb
```

You can also pass multiple `.ulam` modules; they are concatenated in order before parsing (with diagnostics mapped back to each original file):

```fish
cargo run --release -- lib.ulam helpers.ulam scene.ulam [output.glb]
cargo run --release -- -o output.glb lib.ulam scene.ulam
```

If `output.glb` (or `-o` / `--output`) is omitted, the compiler outputs `<last-input>.glb` next to the last input file.

Additional `--<param> <value>` or `--<param>=<value>` options are passed to matching `main` parameters (`int`, `float`, or `bool`; valueless `--<flag>` sets a `bool` parameter to `true`, while omitted parameters use their script default or are required if they have none):

```fish
cargo run --release -- scene.ulam --seed 123 --scale=1.5 --hollow
```

If `main` declares `seed: int` without a default value and `--seed` is omitted, the CLI passes `seed: 47`.

## AI-Assisted Authoring

`ulam` is designed from the ground up to integrate cleanly into automated generation and Vision-Language Model (VLM) critique loops.

For syntax guidelines, strict typing invariants, canonical generator patterns (`gridmesh`), and prompting rules tailored for code-generation models, see the authoring reference:

* [`ai_authoring_guide.md`](docs/ai_authoring_guide.md)

---

## Used By

* [`iso-hex-renderer`](https://github.com/Matthias-Fauconneau/iso-hex-renderer) — Real-time 2.5D isometric hex world in Rust/Vulkano using `ulam` to synthesize modular mangrove and river topology tiles into `.glb` assets.

---

## License

Copyright (c) 2026 Matthias Fauconneau. All rights reserved.

The source code in this repository is published for demonstration, research
evaluation, and portfolio review only. No license is granted to copy,
redistribute, modify, or embed this software into commercial or third-party
projects without prior written permission.

For licensing inquiries or research collaborations, reach out directly at:
**matthias.fauconneau@gmail.com**
