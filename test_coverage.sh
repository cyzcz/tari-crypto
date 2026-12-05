#!/bin/bash
# Prerequisites
# 1. You need LLVM-COV tools:
# $ rustup component add llvm-tools-preview
# 2. and Rust wrappers for llvm-cov:
# $ cargo install cargo-binutils
# 3. The rust name demangler
# $ cargo install rustfilt
# 4. jq
# 5. genhtml
# $ sudo apt install lcov

set -euo pipefail

REPO_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cd "$REPO_ROOT"

COVERAGE_RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C instrument-coverage"
RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-nightly}
echo "Using ${RUSTUP_TOOLCHAIN} toolchain"
LLVM_PROFILE_FILE="./cov_raw/tari_crypto-%m.profraw"

object_args=()
get_binaries() {
  local raw_bins
  raw_bins=$(
    RUSTFLAGS="$COVERAGE_RUSTFLAGS" cargo "+${RUSTUP_TOOLCHAIN}" test --locked --all-features --tests --no-run --message-format=json \
      | jq -r 'select(.profile.test == true) | .filenames[] | select(contains("dSYM") | not)'
  )

  while IFS= read -r bin; do
    if [ -n "$bin" ]; then
      object_args+=(-object "$bin")
    fi
  done <<< "$raw_bins"

  if [ "${#object_args[@]}" -eq 0 ]; then
    echo "Error: no test binaries found for coverage instrumentation" >&2
    exit 1
  fi
}

get_binaries

echo "** Generating ..."
echo "${object_args[*]}"
# Remove old coverage files and recreate raw profile directory
rm -rf cov_raw coverage_report default*.profraw
mkdir -p cov_raw

RUSTFLAGS="$COVERAGE_RUSTFLAGS" LLVM_PROFILE_FILE="${LLVM_PROFILE_FILE}" \
  cargo "+${RUSTUP_TOOLCHAIN}" test --locked --all-features --tests

shopt -s nullglob
profraw_files=(./cov_raw/tari_crypto-*.profraw)
shopt -u nullglob
if [ "${#profraw_files[@]}" -eq 0 ]; then
  echo "Error: no profraw files generated in ./cov_raw" >&2
  exit 1
fi

cargo profdata -- \
  merge -sparse "${profraw_files[@]}" -o ./cov_raw/tari_crypto.profdata

cargo cov -- \
  export \
    --Xdemangler=rustfilt \
    --format=lcov \
    --show-branch-summary \
    --show-instantiation-summary \
    --show-region-summary \
    --ignore-filename-regex='\.cargo' \
    --ignore-filename-regex="rustc" \
    --ignore-filename-regex="\.git" \
    --instr-profile=cov_raw/tari_crypto.profdata \
    "${object_args[@]}" \
    > cov_raw/tari_crypto.lcov

cargo cov -- \
  show \
    --Xdemangler=rustfilt \
    --show-branch-summary \
    --show-instantiation-summary \
    --show-region-summary \
    --ignore-filename-regex='\.cargo' \
    --ignore-filename-regex="rustc" \
    --ignore-filename-regex="\.git" \
    --instr-profile=cov_raw/tari_crypto.profdata \
    "${object_args[@]}" \
    > cov_raw/tari_crypto.txt

if [ -z "${SKIP_HTML+x}" ]; then
  genhtml -o coverage_report cov_raw/tari_crypto.lcov
else
  echo "Skipping html generation"
fi
# open coverage_report/src/index.html
