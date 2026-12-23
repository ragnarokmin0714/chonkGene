#!/bin/sh
# Her figures for the app: made in Blender, each mesh simplified to what a
# pet a couple of hundred pixels tall needs (tools/meshbake) and gzipped,
# beside the model that names them (embedded by chonkgene-render's
# `skin::human_look`): the usual one (figure_blend.py) into figure/, the
# one-to-one one (figure_sheet.py) into figure_sheet/.
#
#   sh assets/species/fox/build_figure.sh usual|sheet
#
# Needs Blender (4.0 is what they were made with) and cargo. The metaballs
# come out a little differently each run, so run it only for the figure
# that changes.
#
# 0.004 (a quarter of a pixel at 100%): her hair and plumes are combed into
# strands (2026-12-22), three times the triangles before this; finer adds
# vertices nobody sees at her size.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
case "${1:-}" in
    usual) script=figure_blend.py out=$here/figure ;;
    sheet) script=figure_sheet.py out=$here/figure_sheet ;;
    *) echo "usage: $0 usual|sheet" >&2; exit 2 ;;
esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
blender -b --factory-startup -P "$here/$script" -- "$work" | grep -E "vertices|Error|Traceback" || true
test -f "$work/human_figure.ron" || { echo "Blender wrote no model" >&2; exit 1; }
cargo build -q --release --manifest-path "$root/tools/meshbake/Cargo.toml"
mkdir -p "$out"
for f in "$work"/*.mesh; do
    name=$(basename "$f" .mesh)
    "$root/tools/meshbake/target/release/meshbake" "$f" "$work/$name.small" 0.004
    gzip -9n < "$work/$name.small" > "$out/$name.mesh.gz"
done
cp "$work/human_figure.ron" "$out/figure.ron"
ls -l "$out"
