#!/usr/bin/env fish

if test (count $argv) -lt 1
    echo "Usage: ulam-sym.fish <symbol>... [--] [file.ulam...]" >&2
    exit 1
end

set -l syms
set -l files
set -l after_sep 0

for arg in $argv
    if test $after_sep -eq 0; and test "$arg" = "--"
        set after_sep 1
    else if test $after_sep -eq 1
        set -a files $arg
    else if string match -q '*.ulam' -- $arg; and test -f "$arg"
        set -a files $arg
    else
        set -a syms $arg
    end
end

if test (count $syms) -eq 0
    echo "Usage: ulam-sym.fish <symbol>... [--] [file.ulam...]" >&2
    exit 1
end

if test (count $files) -eq 0
    set files **/*.ulam
end
if test (count $files) -eq 0
    echo "No .ulam files found." >&2
    exit 1
end

set -l grammar_dir (dirname (realpath (status filename)))
set -l repo_root (dirname (dirname $grammar_dir))
set -l ts_bin $grammar_dir/node_modules/.bin/tree-sitter

set -l ulam_bin ""
if test -x $repo_root/target/release/ulam
    set ulam_bin $repo_root/target/release/ulam
else if test -x $repo_root/target/debug/ulam
    set ulam_bin $repo_root/target/debug/ulam
else if command -q ulam
    set ulam_bin ulam
end

set -l abs_files
for f in $files
    set -l rf (realpath $f)
    if not contains -- $rf $abs_files
        set -a abs_files $rf
    end
end

set -l quoted_syms
for s in $syms
    set -a quoted_syms "\"$s\""
end
set -l pred "#any-of? @name "(string join " " $quoted_syms)

set -l query_file (mktemp --suffix=.scm)
set -l slice_file (mktemp --suffix=.ulam)
printf '%s\n' \
    "((function_definition name: (identifier) @name) @def ($pred))" \
    "((type_alias name: (type_identifier (identifier) @name)) @def ($pred))" \
    "((let_declaration name: (identifier) @name) @def ($pred))" \
    > $query_file

set -l found 0
set -l current_file ""

for line in (begin; pushd $grammar_dir >/dev/null; $ts_bin query $query_file $abs_files 2>/dev/null; popd >/dev/null; end)
    if string match -qr '^/' -- $line; and test -f "$line"
        set current_file $line
        continue
    end
    set -l cap (string match -r '.*capture:.*def, start: \((\d+), \d+\), end: \((\d+), \d+\)' -- $line)
    if test (count $cap) -eq 3; and test -n "$current_file"
        set -l s (math $cap[2] + 1)
        set -l e (math $cap[3] + 1)
        set found 1
        set -l rel_file (string replace -r "^"(pwd)"/" "" -- $current_file)
        echo "--- $rel_file:$s-$e ---"
        if test -n "$ulam_bin"
            sed -n "$s,$e"p $current_file > $slice_file
            $ulam_bin --highlight $slice_file
        else
            sed -n "$s,$e"p $current_file
        end
    end
end

rm -f $query_file $slice_file

if test $found -eq 0
    echo "Symbols not found: "(string join ", " $syms) >&2
    exit 1
end
