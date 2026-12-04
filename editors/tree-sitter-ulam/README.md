# tree-sitter-ulam

Tree-sitter grammar and highlight/locals/indents queries for the Ulam procedural 3D modeling language (`.ulam`).

## Development

```bash
npm install
npx tree-sitter generate
npx tree-sitter test
```

## Parsing & Highlighting `.ulam` Files

```bash
npx tree-sitter parse ../../examples/common.ulam
npx tree-sitter highlight ../../examples/common.ulam
```
