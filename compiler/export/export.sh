#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# export.sh RATTLE OUTPUT CRATE...: writes one contract's words file.
#
# RATTLE is the `rattle/` folder of Rattle's checkout at the pinned commit, once its bootstrap has built antt and
# `build/mounts`. Each CRATE is one line of stage0's list, "name root dependency...", a root under RATTLE written
# `@rattle/...`. The last crate is the contract. WORK keeps every step, so a run goes on from where the last stopped.

set -euo pipefail
shopt -s inherit_errexit

here=$(dirname "$(realpath "$0")")
rattle=$(realpath "$1") output=$(realpath -m "$2")
shift 2
last=${*: -1}
contract=${last%% *}
work=$(realpath -m "${WORK:-$(mktemp -d)}")
front=$work/front
mkdir -p "$work/entry" "$front"
rm -f "$output"

write_crates() {
  local crate
  for crate; do echo "${crate//@rattle\//$rattle/}"; done
  echo "ratelix_entry $work/entry/main.rt alloc bump bsc $contract"
}

sed "s/CONTRACT/$contract/g" "$here/entry.rt" > "$work/entry/main.rt"
write_crates "$@" > "$work/crates"

# Rattle's stage0 makes the MIR and surveys its items, then links for x86-64 Linux; the stand-in stops it there.
rm -f "$front/src/Layout.antt"
RATELIX_ANTT=${ANTT:-$rattle/build/cargo/release/antt} ANTT=$here/front-only.sh WORK=$front \
  "$rattle/reference/stage0/stage0.sh" --unproved "$work/crates" "$work/unlinked" || true
[ -e "$front/src/Layout.antt" ] || { echo "error: Rattle's front end made no program" >&2; exit 1; }

cd "$front"
export LC_ALL=C ANTT=${ANTT:-$rattle/build/cargo/release/antt} imports=$work/imports
cat "$rattle/bootstrap/imports" "$here/imports" > "$imports"
source "$rattle/bootstrap/modules.sh"
grep -q '"RatelixExport"' antt-project.json ||
  sed -i "s|\"mounts\": {|& \"RatelixExport\": \"$here\",|" antt-project.json

# One file per item the program needs, named by its key. Routines are the backend's own.
rm -rf exported && mkdir exported
grep -E '^(code|stub|constant|data|zeros) ' items | grep -v ' routine_item ' |
  while read -r _ key _ _ _ item; do echo "$item" > "exported/$key"; done

record() {
  echo "record_of Whole Statics ($(cat "exported/$1"))" | evaluate "Record$1" 'Option (List ℕ)' Whole Statics
}
export -f record
ls exported | each record

ids=$(sed -En 's/^(code|stub) [0-9]+ .* function_item \(callee ([0-9]+) C\.no_args\)$/\2/p' items)
echo "paths_of Every ($(list $ids))" |
  imports=$rattle/reference/stage0/imports evaluate EntryPaths 'List (List ℕ)' Every
paths=$(tr -d '\n' < EntryPaths | awk -v RS='[]]' '
  { path = ""; for (i = 1; i <= NF; i++) if (sub(/^\(*/, "", $i) && $i ~ /^[0-9]+$/) path = path sprintf("%c", $i + 0) }
  path != "" { print path }')

entry_key() {
  local id
  id=$(paste -d' ' <(echo "$ids") <(echo "$paths") | sed -n "s/^\([0-9]*\) ratelix_entry::$1$/\1/p")
  [ "$id" ] || { echo "error: the program has no ratelix_entry::$1" >&2; exit 1; }
  sed -En "s/^(code|stub) ([0-9]+) .* function_item \(callee $id C\.no_args\)$/\2/p" items
}

{
  echo "ratelix-words 1"
  for key in $(ls exported); do
    ! grep -qx none "Record$key" || { echo "error: item $key ($(cat "exported/$key")) has no record" >&2; exit 1; }
    grep -oE '[0-9]+' "Record$key" | paste -sd' '
  done
  echo "2 $(entry_key run) $(entry_key start)"
} > "$output.new"
mv "$output.new" "$output"
