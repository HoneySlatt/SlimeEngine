#!/usr/bin/env bash
# Builds Jolt 5.7.0, its source taken through Nix, once for each variant the trial compares:
#   single  single precision, the same bits everywhere
#   double  positions in double precision, the same bits everywhere
#   fast    single precision, without the promise of the same bits
# Usage, inside `nix develop`: trial/build-jolt.sh [variant ...]
set -euo pipefail
cd "$(dirname "$0")"
rev=$(python3 -c 'import json; print(json.load(open("../flake.lock"))["nodes"]["nixpkgs"]["locked"]["rev"])')
source=$(nix-build ./jolt.nix -I "nixpkgs=https://github.com/NixOS/nixpkgs/archive/$rev.tar.gz" --no-out-link)
# Nix's compiler adds flags that harden a program and slow it; Rust's code has none of them.
export NIX_HARDENING_ENABLE=""
for variant in "${@:-single}"; do
    double=OFF; same=ON
    [ "$variant" = double ] && double=ON
    [ "$variant" = fast ] && same=OFF
    # No link-time optimisation: the objects are linked by rustc's linker, which does not read
    # GCC's. Jolt's own flags for speed otherwise, AVX2 included, as Rapier gets x86-64-v3.
    cmake -S shim -B "target/jolt/$variant" -DJOLT_SOURCE="$source" -DCMAKE_BUILD_TYPE=Distribution \
        -DDOUBLE_PRECISION=$double -DCROSS_PLATFORM_DETERMINISTIC=$same \
        -DINTERPROCEDURAL_OPTIMIZATION=OFF -DGENERATE_DEBUG_SYMBOLS=OFF -DENABLE_ALL_WARNINGS=OFF \
        -DTARGET_UNIT_TESTS=OFF -DTARGET_HELLO_WORLD=OFF -DTARGET_PERFORMANCE_TEST=OFF \
        -DTARGET_SAMPLES=OFF -DTARGET_VIEWER=OFF -DJPH_USE_VK=OFF -DJPH_USE_DX12=OFF \
        -DJPH_USE_MTL=OFF -DJPH_USE_CPU_COMPUTE=OFF -DENABLE_OBJECT_STREAM=OFF >/dev/null
    cmake --build "target/jolt/$variant" -j "${JOBS:-5}" --target jolt_shim | tail -1
done
