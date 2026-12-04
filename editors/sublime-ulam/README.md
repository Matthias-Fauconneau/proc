# Ulam Syntax for `syntect` / Sublime Text / `bat`

Provides `Ulam.sublime-syntax` (`source.ulam`) for `.ulam` files.

## Using with `syntect` (Rust)

Load the directory with `SyntaxSetBuilder::add_from_folder("editors/sublime-ulam", true)` and look up by extension (`"ulam"`) or scope (`"source.ulam"`).

## Using with `bat`

```bash
mkdir -p "$(bat --config-dir)/syntaxes"
cp Ulam.sublime-syntax "$(bat --config-dir)/syntaxes/"
bat cache --build
```
