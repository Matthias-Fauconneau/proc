# Authoring Procedural `.ul` Scripts with AI

This guide covers how to prompt, structure, and refine declarative 3D modeling scripts in `.ul` using Vision-Language Models (VLMs) and LLMs. 

The language compiles directly to binary GLB assets using strict structural typing, lexical scoping, and deterministic math primitives. Understanding its core syntax and constraints ensures your AI assistant writes valid, executable models on the first pass.

## System Prompt & DSL Specification

When collaborating with an LLM, provide the following concise grammar and behavioral spec in your system prompt or initial context window:

```markdown
You are an expert procedural 3D modeling engineer writing declarative `.ul` scripts.
Adhere strictly to the language specification:

1. Types & Records:
   - Pure structural typing. No nominal struct definitions.
   - Transparent aliases: `type Vec3 = { x: float, y: float, z: float };`
   - Primitives: `float`, `int`, `bool`, `surface`
   - Record literals use `{ field: value, ... }`
   - Vertex standard: `{ pos: { x: float, y: float, z: float }, color: { r: float, g: float, b: float } }`

2. Variables & Bindings:
   - `let` only for globals: `x = 1.0;` is a scope-local binding.
   - Semicolons terminate all bindings and expression statements.

3. Functions:
   - `fn name(param: Type = default) -> ReturnType { ... }`
   - Expression syntax with optional `=` is valid: `fn square(x: float) = x * x;`
   - Scopes are strictly lexical; inner functions capture enclosing state cleanly.

4. Pipelines & Math:
   - Scalar pipe `|>`: passes the left operand as the first argument: `mesh |> translate(x: 1.0)`.
   - Grid mapping `|>>`: maps across parametric surfaces: `gridmesh(res_u: 30, res_v: 15) |>> fn(u: float, v: float) { ... }`.
   - All randomness MUST be deterministic via `rand(seed: int, index: int = 0) -> float`. Do not use non-deterministic calls.
```

## Variable Bindings and Pipelines

Variables are immutable. Rebind the same identifier sequentially within a scope to transform values step by step:

```ulam
width = base_width * profile(u)
width = width * (1.0 - v * taper)

pos = {
    x: (u - 0.5) * width,
    y: v * length,
    z: height_curve(u, v)
}
```

Use pipeline operators when chaining data through functions:

* Scalar pipe (`|>`): passes a single value as the first argument to the next function.
* Pipe map (`|>>`): maps a function over each element of a collection.

```ulam
// Transform a geometric entity through an operation chain
surface = base_surface |> rotate_z(angle) |> translate(offset)

// Map an operation over a collection of surfaces
branches = segments |>> grow_surface
```

## Idiomatic Script Anatomy

Every `.ul` script follows a standard declarative flow: alias contracts, math functions, helper generators, and a single pipeline assembling the final geometry.

```ulam
// --- Type Aliases ---
type vec3 = { x: float, y: float, z: float };
type color = { r: float, g: float, b: float };
type vertex = { pos: vec3, color: color };

// Module-level constants
let pi = 3.14159265359

// --- Helpers ---
fn smoothstep(edge0: float, edge1: float, x: float) -> float {
    t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
    t * t * (3 - 2 * t)
}

// --- Parametric Geometry Generators ---
fn leaf_lamina(seed: int = 42) -> surface {
    gridmesh(res_u: 48, res_v: 24, fn(u: float, v: float) -> vertex {
        // Normalized [u,v] domain in [0, 1]
        length = 70;
        max_half_width = 18;

        // Planar silhouette
        width_profile = sin(u * pi);
        x = v * max_half_width * width_profile;
        y = u * length;

        // Central midrib prominence & lateral decay
        rib_decay = exp(-35 * v * v);
        midrib = (1 - u) * rib_decay;
        z = (midrib * 2.2) - (v * v / 2);

        // Underside color styling: pale olive lamina with a lighter yellowish rib
        {
            pos: { x: x, y: y, z: z },
            color: {
                r: 0.52 + midrib * 0.20,
                g: 0.60 + midrib * 0.15,
                b: 0.44 + midrib * 0.05
            }
        }
    }
}

// --- Assembly ---
main = leaf_lamina(seed: 101)
    |> translate({ x: 0, y: 0, z: 1 })
```

## 4. Troubleshooting Common AI Generation Mistakes

- Records are anonymous and structural.
- rand(seed: int, x: int, y: int, z: int) is deterministic. The functional PRNG of a pure declarative language.
- Use functional reassignment aka shadow binding: `x = x + 1;`.
- All variable names exist in the immediate lexical scope.
- Return records strictly conform to the expected structural type aliases.

## 5. Automated Critique & Feedback Loop

If you are running the compiler inside an automated critique or agentic loop (e.g., using `zerostack` or a local pipeline), pipe the compiler's diagnostic stream directly back to the LLM. 

Error reporting provides precise dual-span labels (pointing both to the type annotation and the offending expression).
Let me know if framing the error with a prompt helps.
