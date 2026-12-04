# tree-sitter-ulam

Tree-sitter grammar and `highlights`/`locals`/`indents` queries for the Ulam procedural 3D modeling language (`.ulam`).

## Development

```fish
npm install
npx tree-sitter generate
npx tree-sitter test
```

## Parsing & Querying `.ulam` Files

```fish
npx tree-sitter parse ../../examples/common.ulam
npx tree-sitter query queries/highlights.scm ../../examples/common.ulam
```

## Symbol Lookup (`ulam-sym.fish`)

`ulam-sym.fish` uses Tree-sitter to locate `fn`, `type`, and `let` definitions by name and prints their exact bodies (syntax-highlighted via `ulam --highlight` when a compiled `ulam` binary is available). It is symlink-safe (`ln -s .../ulam-sym.fish ~/.local/bin/ulam-sym`).

```fish
# Query one or more symbols across all *.ulam / **/*.ulam files in the workspace
./ulam-sym.fish clamp Vec3 pi

# Query specific files (or separate symbols from files with --)
./ulam-sym.fish clamp Vec3 ../../examples/common.ulam
./ulam-sym.fish clamp Vec3 -- ../../examples/*.ulam
```
