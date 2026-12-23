#!/bin/bash
# Deletes everything in a downloaded Satisfactory depot except the files that Alignak's import
# reads. The game won't run afterwards. Run it again after downloading a newer depot.
#
#   scripts/trim-depot.sh                      show what would be deleted
#   scripts/trim-depot.sh --delete             delete it, permanently
#   scripts/trim-depot.sh [--delete] FOLDER    use a depot somewhere else

set -euo pipefail

depot="$HOME/Library/Application Support/Steam/Steam.AppBundle/Steam/Contents/MacOS/steamapps/content/app_526870/depot_526871"

docs="./CommunityResources/Docs/en-US.json"
index="./FactoryGame/Content/Paks/FactoryGame-Windows.utoc"
contents="./FactoryGame/Content/Paks/FactoryGame-Windows.ucas"

fail() {
    echo "trim-depot: $1" >&2
    exit 1
}

delete=false
if [[ "${1-}" == "--delete" ]]; then
    delete=true
    shift
fi
[[ $# -le 1 ]] || fail "too many arguments"
[[ "${1-}" != -* ]] || fail "unknown option: $1"
depot="${1-$depot}"

# Everything below works on relative paths inside this folder.
cd -- "$depot" || fail "can't open the depot"
depot="$(pwd -P)"

# Don't touch a folder that isn't the depot, or a depot that wouldn't import afterwards.
[[ "$(basename "$depot")" == "depot_526871" ]] || fail "not a depot_526871 folder: $depot"
for file in "$docs" "$index" "$contents"; do
    [[ -f "$file" && ! -L "$file" && -s "$file" ]] || fail "missing or empty, so nothing was deleted: $file"
done

# find doesn't follow symbolic links, so this stays inside the depot.
unwanted=(. ! -type d ! -path "$docs" ! -path "$index" ! -path "$contents")

echo "Depot: $depot"
echo
echo "Keeping:"
du -h "$docs" "$index" "$contents"
echo
echo "Deleting (files over 100 MB are listed):"
find "${unwanted[@]}" -size +100M -exec du -h {} +
find "${unwanted[@]}" -exec stat -f %z {} + |
    awk '{ bytes += $1 } END { printf "Total: %d files, %.1f GB\n", NR, bytes / 1e9 }'
echo

if ! $delete; then
    echo "Nothing was deleted. Run again with --delete to delete these files."
    exit
fi

find "${unwanted[@]}" -delete
find . -mindepth 1 -type d -empty -delete
echo "Done. The depot is now $(du -sh . | cut -f1 | tr -d ' ')."
