#!/usr/bin/env fish

set -l repo_root (realpath (dirname (status filename))/..)
set -l src_dir "$repo_root/examples"
set -l assets_repo "$repo_root/gh-assets"
set -l dest_dir "$assets_repo/ulam"
set -l readme "$repo_root/README.md"

if not test -d "$assets_repo/.git"
    echo "Error: $assets_repo is not a git repository." >&2
    exit 1
end

argparse 'm/message=' -- $argv
or exit 1

set -l msg "feat(ulam): update gallery image assets"
if set -q _flag_message
    set msg $_flag_message
end

set -l files $argv
if test (count $files) -eq 0
    # Default to only the PNGs referenced in README.md's gallery
    set files (grep -oE 'gh-assets/master/ulam/[^"]+\.png' "$readme" | sed 's|gh-assets/master/ulam/||' | sort -u)
end

mkdir -p "$dest_dir"

for name in $files
    set -l base (basename "$name")
    if test -f "$src_dir/$base"
        cp -u "$src_dir/$base" "$dest_dir/$base"
    else
        echo "Warning: $src_dir/$base not found, skipping." >&2
    end
end

if test -z (git -C "$assets_repo" status --porcelain ulam | string collect)
    echo "No changes in gh-assets/ulam."
    exit 0
end

git -C "$assets_repo" add ulam/
and git -C "$assets_repo" status --short ulam/
and git -C "$assets_repo" commit -m "$msg"
and git -C "$assets_repo" push
