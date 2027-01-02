"""Turn a furni_index.jsonl from the furniture index into the compact tab-separated table that Agent embeds.

Usage:
    python tools/furni_index.py <furni_index.jsonl> <plugins/agent/src/furni_index.tsv>

Columns: code, description, colours, tags, size, rotations, variant descriptions.
Ads are dropped, as are rows without a description. Whitespace is collapsed so
every record stays on one line; tabs and pipes are replaced because they are
the column and variant separators.
"""

import json
import os
import sys


def clean(text):
    return " ".join(str(text).split()).replace("|", "/")


def compact(source, target):
    rows = []
    with open(source, encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            record = json.loads(line)
            code = record.get("className", "").strip()
            if not code or code.startswith("ads_"):
                continue
            desc = clean(record.get("desc", ""))
            if not desc:
                continue
            colors = ",".join(text for text in (clean(c) for c in record.get("colors") or []) if text)
            tags = ",".join(text for text in (clean(t) for t in record.get("tags") or []) if text)
            dims = record.get("dims") or {}
            size = f"{dims['x']}x{dims['y']}" if "x" in dims and "y" in dims else ""
            rotations = ",".join(str(rotation) for rotation in record.get("rotations") or [])
            variants = "|".join(
                f"{key}={clean(value['desc'])}"
                for key, value in (record.get("variants") or {}).items()
                if value.get("desc")
            )
            rows.append((code, desc, colors, tags, size, rotations, variants))
    rows.sort(key=lambda row: row[0])
    offset = 0
    with open(target, "w", encoding="utf-8", newline="\n") as handle:
        for row in rows:
            line = "\t".join(row) + "\n"
            handle.write(line)
            offset += len(line.encode("utf-8"))
    offsets = []
    offset = 0
    for row in rows:
        offsets.append(f"({json.dumps(row[0])}, {offset})")
        offset += len(("\t".join(row) + "\n").encode("utf-8"))
    index_path = os.path.splitext(target)[0] + "_offsets.rs"
    with open(index_path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("&[\n" + ",\n".join(offsets) + ",\n]\n")
    return len(rows)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    written = compact(sys.argv[1], sys.argv[2])
    print(f"{written} furni written to {sys.argv[2]} ({os.path.getsize(sys.argv[2])} bytes)")
