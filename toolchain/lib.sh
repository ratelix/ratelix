# Copyright 2026 The Ratelix Authors
# SPDX-License-Identifier: Apache-2.0

set -euo pipefail

toolchain_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly toolchain_dir
readonly container_platform=linux/amd64

fail() {
  echo "error: $*" >&2
  exit 1
}

pin() {
  awk -v key="$1" '$1 == key { print $2; found = 1 } END { exit !found }' "$toolchain_dir/rattle.rev" ||
    fail "rattle.rev has no $1"
}

# Git without system or user configuration, replace refs or grafts, so nobody outside can change its answers.
shielded_git() {
  env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES \
    GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_NO_REPLACE_OBJECTS=1 GIT_GRAFT_FILE=/dev/null \
    git -c core.autocrlf=false "$@"
}

sha256() {
  if command -v sha256sum > /dev/null; then
    sha256sum | cut -d ' ' -f 1
  else
    shasum -a 256 | cut -d ' ' -f 1
  fi
}

# The archive holds every path, mode, link target and byte of the commit, in one order.
tree_sha256() {
  shielded_git -C "$1" archive --format=tar "$(pin commit)" | sha256
}

absolute() {
  mkdir -p "$1"
  (cd "$1" && pwd -P)
}

repository_of() {
  shielded_git -C "$1" rev-parse --show-toplevel
}

require_outside() {
  local path=$1 repository
  repository=$(cd "$toolchain_dir/.." && pwd -P)
  case "$path/" in
    "$repository"/*) fail "$path is inside the repository; outputs go outside it" ;;
  esac
}

require_pinned_checkout() {
  local head
  head=$(shielded_git -C "$1" rev-parse HEAD) || fail "$1 is not a git checkout"
  [ "$head" = "$(pin commit)" ] || fail "$1 is at $head, not at the pin $(pin commit)"
}

toolchain_image() {
  local tag
  tag=ratelix-toolchain:$(sha256 < "$toolchain_dir/Dockerfile" | cut -c 1-16)
  docker image inspect "$tag" > /dev/null 2>&1 ||
    docker build --platform "$container_platform" --tag "$tag" "$toolchain_dir" >&2
  echo "$tag"
}

# Runs as the caller's user, so every file it writes under /out belongs to them.
in_container() {
  docker run --rm --platform "$container_platform" \
    --cpus "${RATELIX_CPUS:-6}" --memory "${RATELIX_MEMORY:-32g}" \
    --user "$(id -u):$(id -g)" --env USER=builder --env HOME=/out/home --env CARGO_HOME=/out/cargo-home \
    "$@"
}

# The repository as the container sees it: a copy at /work, with the pinned Rattle at toolchain/rattle,
# where the project files' mounts expect it.
copy_repository_script() {
  cat <<'SCRIPT'
mkdir -p /work /out/home
tar -C /src --exclude=./.git --exclude=./tools/target --exclude=./toolchain/rattle -cf - . | tar -C /work -xf -
ln -sfn /rattle /work/toolchain/rattle
SCRIPT
}
