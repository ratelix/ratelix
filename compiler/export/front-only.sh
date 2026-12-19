#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

# Stands in for antt while Rattle's stage0 runs: it passes every call on, but refuses the first step of the x86-64
# link, so the run stops once the MIR is made and its items are surveyed.

set -euo pipefail

for argument; do
  [ "$argument" != src/Target.antt ] || { echo "export: the MIR and its items are made" >&2; exit 1; }
done
exec "$RATELIX_ANTT" "$@"
