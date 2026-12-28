#!/bin/bash
# bash tools/pack.sh TARGET FOLDER : builds the program for one system, packs it, unpacks it again, and starts what came out: Boston in
# python-stdnum must give the known answer. Used by .github/workflows/release.yml, and by hand on each system:
#   aarch64-apple-darwin          a Mac with an M chip
#   x86_64-apple-darwin           a Mac with an Intel chip (on an M chip: rustup target add x86_64-apple-darwin; Rosetta starts it)
#   x86_64-unknown-linux-musl     Linux; rustup target add TARGET first. Needs no file of the system, so it runs on every Linux
#   aarch64-unknown-linux-musl    the same on ARM
#   x86_64-pc-windows-msvc        Windows, in the bash of Git for Windows, with the C++ tools of Visual Studio
set -eu
target="$1"; mkdir -p "$2"; out="$(cd "$2" && pwd)"
. "$(dirname "$0")/../proof/env.sh"; need_stdnum
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"; name="grepback-$version-$target"
case "$target" in
  # Without this, Windows asks for a runtime of Visual C++ that many computers do not have.
  *-windows-msvc) export RUSTFLAGS="-C target-feature=+crt-static"; end=.exe; file="$name.zip" ;;
  *) end=; file="$name.tar.gz" ;;
esac
cargo build --release --offline --locked --target "$target" -p grepback
pack="$(mktemp -d "$lab/pack.XXXXXX")"; trap 'rm -r "${pack:?}"' EXIT; mkdir "$pack/$name" "$pack/again"
# Everything lies at the top of the archive, so `tar -xzf FILE grepback` takes only the program.
cp "target/$target/release/grepback$end" LICENSE README.md README.ar.md "$pack/$name/"
if grep -aqF "$HOME" "$pack/$name/grepback$end"; then echo "The program holds the name of a folder of this computer" >&2; exit 1; fi
case "$file" in
  *.zip) if command -v 7z > /dev/null; then (cd "$pack/$name" && 7z a -bso0 ../new.zip ./*); else (cd "$pack/$name" && zip -q ../new.zip ./*); fi
    mv "$pack/new.zip" "$out/$file"; unzip -q "$out/$file" -d "$pack/again" ;;
  # No name of a person inside: tar writes down whose files these were. The two kinds of tar say it differently.
  *) if tar --version | grep -q GNU; then plain="--owner=0 --group=0 --numeric-owner"; else plain="--uid 0 --gid 0 --uname= --gname="; export COPYFILE_DISABLE=1; fi
    tar $plain -czf "$out/$file" -C "$pack/$name" "grepback$end" LICENSE README.md README.ar.md; tar -xzf "$out/$file" -C "$pack/again" ;;
esac
new="$pack/again/grepback$end"
say="$("$new" --version)"; [ "$say" = "grepback $version" ] || { echo "It says: $say" >&2; exit 1; }
"$new" -C "$stdnum" --fresh --tip eca9f52222a97270f7774092e6a7765f6e92eaf1 Boston > "$pack/say.txt"
for want in "871 changes" "Gone 3 May 2026, 526 to 0" "5d4ad17" "Came 23 Jul 2010" "stdnum/oui.dat"; do
  grep -qF "$want" "$pack/say.txt" || { cat "$pack/say.txt"; echo "This is missing in the answer: $want" >&2; exit 1; }
done
echo "$file, $(($(wc -c < "$out/$file") / 1024)) KB: started, and the answer is right"
