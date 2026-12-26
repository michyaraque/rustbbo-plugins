#!/bin/sh
# Looks at the folder of a plugin before anything of it runs.
set -eu
name="$1"
dir="plugins/$name"

refuse() {
  echo "::error::$name $1"
  exit 1
}

[ -e "$dir/Cargo.lock" ] || refuse "needs its Cargo.lock"
tr -d '\r' < "$dir/Cargo.toml" | grep -qx "name = \"$name\"" || refuse "has another name in its Cargo.toml: it must be the one of its folder"
[ -z "$(find "$dir" -type l)" ] || refuse "has links"
for bad in .cargo rust-toolchain rust-toolchain.toml build.rs; do
  [ ! -e "$dir/$bad" ] || refuse "has $bad"
done
! grep -Eq '^ *build *=' "$dir/Cargo.toml" || refuse "has a program that runs while it is built"
