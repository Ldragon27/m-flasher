#!/bin/sh
set -eu
repo=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
exec cargo run --quiet --release --manifest-path "$repo/Cargo.toml" -- inspect-firmware "$@"
