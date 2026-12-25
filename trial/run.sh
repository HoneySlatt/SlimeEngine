#!/usr/bin/env bash
# Builds and runs the trial in one of its builds, its memory capped.
# Usage, inside `nix develop`: trial/run.sh <single|double|fast|plain> <the trial's arguments ...>
#   single  Jolt in single precision, each library in its mode of the same bits
#   double  Jolt with positions in double precision
#   fast    neither library in its mode of the same bits, Rapier without threads
#   plain   Rapier built without threads: what its times on one thread are taken with
set -euo pipefail
cd "$(dirname "$0")"
build=$1; shift
export TRIAL_JOLT=single RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=mold"
features=()
case $build in
    double) export TRIAL_JOLT=double ;;
    fast) export TRIAL_JOLT=fast; features=(--no-default-features --features wide) ;;
    plain) features=(--no-default-features --features same) ;;
esac
export CARGO_TARGET_DIR="$PWD/target/$build" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-5}"
cargo build --release --quiet "${features[@]}"
# 6 GB of address space: a world of a million things and its copies are under 1 GB.
ulimit -v "${CAP:-6000000}"
exec ${PIN:+taskset -c "$PIN"} "$CARGO_TARGET_DIR/release/trial" "$@"
