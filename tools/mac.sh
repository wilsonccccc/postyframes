#!/usr/bin/env bash
set -euo pipefail
tag=${1:?use: tools/mac.sh v1.2.0 [owner/name] [--keep]}
repo=${2:-xhusnain/postyframes}
keep=${3:-}
[ "$(uname -s)" = Darwin ] || { echo "The Mac files are built on a Mac"; exit 1; }
cd "$(dirname "$0")/.."
grep -qx "version = \"${tag#v}\"" Cargo.toml || { echo "Cargo.toml is not at ${tag#v}"; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Files are changed here, so this would not be what $tag holds"; exit 1; }

there() {
  gh release view "$tag" -R "$repo" --json isDraft,assets --jq "if .isDraft then ([.assets[] | select(.name | test(\"-macos-(apple|intel)[.]tar[.]gz\"))] | length) else 4 end"
}

if [ "$keep" != --keep ]; then
  want=$(gh api "repos/$repo/commits/$tag" --jq .sha)
  [ "$(git rev-parse HEAD)" = "$want" ] || { echo "$tag is $want, and here is $(git rev-parse HEAD)"; exit 1; }
  [ "$(there)" != 4 ] || { echo "The Mac files of $tag are there already"; exit 0; }
fi

export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
rustup target add aarch64-apple-darwin x86_64-apple-darwin wasm32-unknown-unknown
cargo build --release --locked --lib --target wasm32-unknown-unknown
mkdir "$work/pack"
cp README.md GUIDE.md LICENSE licenses/THIRD-PARTY.txt "$work/pack/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/postyframes_web.wasm" "$work/pack/postyframes.wasm"
for pair in aarch64-apple-darwin:apple x86_64-apple-darwin:intel; do
  target=${pair%:*}
  file=postyframes-$tag-macos-${pair#*:}.tar.gz
  cargo build --release --locked --bin postyframes --target "$target"
  cp "${CARGO_TARGET_DIR:-target}/$target/release/postyframes" "$work/pack/postyframes"
  said=$("$work/pack/postyframes" version 2>&1 || true)
  [ "$said" = "postyframes ${tag#v}" ] || [ "$target" = x86_64-apple-darwin ] || { echo "The program says \"$said\", not \"postyframes ${tag#v}\""; exit 1; }
  for made in postyframes postyframes.wasm; do
    if LC_ALL=C grep -qaF "$HOME" "$work/pack/$made"; then echo "$made still names the folder $HOME"; exit 1; fi
  done
  tar --uid 0 --gid 0 --uname root --gname root -C "$work/pack" -czf "$work/$file" .
  (cd "$work" && shasum -a 256 "$file" > "$file.sha256")
done
if [ "$keep" = --keep ]; then
  mkdir -p target/mac
  cp "$work"/postyframes-* target/mac/
  ls -l target/mac
  exit 0
fi
[ "$(there)" != 4 ] || { echo "The Mac files of $tag came from another Mac in the meantime"; exit 0; }
gh release upload "$tag" "$work"/postyframes-* -R "$repo" --clobber
echo "The Mac files of $tag are in the draft"
