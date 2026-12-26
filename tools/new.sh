#!/bin/sh
# Writes the names of the plugins whose version is not in the published list: `sh tools/new.sh index.json <commit of that list>`.
set -eu
list="$1"
commit="$2"

for folder in plugins/*/; do
  name=$(basename "$folder")
  version=$(tr -d '\r' < "$folder/Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1)
  if ! jq -e --arg id "$name" --arg version "$version" 'any(.plugins[]; .id == $id and .version == $version)' "$list" > /dev/null; then
    echo "$name"
  elif [ -n "$commit" ] && ! git diff --quiet "$commit" HEAD -- "$folder" ":!$folder/README.md" ":!$folder/Cargo.lock" ":!$folder/pictures"; then
    echo "::error::$name has changed since it was published: raise its version" >&2
    exit 1
  fi
done
