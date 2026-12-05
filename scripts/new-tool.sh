#!/usr/bin/env bash
# Create a new tool from a template:
#   scripts/new-tool.sh <name> ["one-line description"] [--template python-serial-tool]
# Creates tools/<name>/<name>, README.md and requirements.txt with the name and
# description filled in. Then edit the TODOs and run ./install.sh <name>.
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TEMPLATE=python-serial-tool
NAME=""
DESC=""
while (($#)); do
    case "$1" in
        --template) TEMPLATE="$2"; shift 2 ;;
        -h|--help) sed -n '2,5p' "$0" | sed 's/^# \{0,1\}//'
                   echo "templates: $(ls "$REPO/templates" | tr '\n' ' ')"; exit 0 ;;
        *) if [[ -z "$NAME" ]]; then NAME="$1"; else DESC="$1"; fi; shift ;;
    esac
done
[[ -n "$NAME" ]] || { echo "usage: $0 <name> [\"description\"] [--template T]" >&2; exit 2; }
[[ "$NAME" =~ ^[a-z][a-z0-9-]*$ ]] || { echo "name must be lowercase letters, digits, dashes" >&2; exit 2; }
SRC="$REPO/templates/$TEMPLATE"
DST="$REPO/tools/$NAME"
[[ -d "$SRC" ]] || { echo "no template $TEMPLATE in $REPO/templates" >&2; exit 1; }
[[ ! -e "$DST" ]] || { echo "$DST already exists" >&2; exit 1; }
if command -v "$NAME" >/dev/null 2>&1; then
    echo "warning: '$NAME' already exists on PATH ($(command -v "$NAME")); pick another name?" >&2
fi
DESC="${DESC:-One-line description of the tool.}"

mkdir -p "$DST"
cp -r "$SRC"/. "$DST"/
mv "$DST/TOOLNAME" "$DST/$NAME"
ENV="$(echo "$NAME" | tr 'a-z-' 'A-Z_')_PORT"
esc() { printf '%s' "$1" | sed -e 's/[\/&|]/\\&/g'; }
for f in "$DST/$NAME" "$DST/README.md"; do
    sed -i -e "s|One-line description of the tool\.|$(esc "$DESC")|g" \
           -e "s|TOOLNAME_PORT|$ENV|g" \
           -e "s|TOOLNAME|$NAME|g" "$f"
done
chmod +x "$DST/$NAME"
echo "created $DST"
echo "next:"
echo "  1. edit the TODOs in tools/$NAME/$NAME (USB ids, protocol, read_value) and README.md"
echo "  2. ./install.sh $NAME"
echo "  3. $NAME find && $NAME info"
