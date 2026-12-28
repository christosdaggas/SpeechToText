#!/usr/bin/env bash
# Check a release binary before packaging it: version, native engine, Vulkan
# backend, and no workstation paths.
# Copyright (C) 2026 Christos A. Daggas
# SPDX-License-Identifier: MIT
#
#   scripts/check-release-binary.sh BINARY VERSION
set -euo pipefail

BIN=$1
VERSION=$2
[ "$("$BIN" --version)" = "Speech to Text $VERSION" ] || {
    echo "error: the binary version does not match Cargo.toml" >&2; exit 1
}
[ "$("$BIN" --engine-version)" = "whisper.cpp 1.9.5" ] || {
    echo "error: unexpected native Whisper engine version" >&2; exit 1
}
grep -qa ggml_vulkan "$BIN" || { echo "error: Vulkan backend is missing" >&2; exit 1; }
if grep -qaF "$HOME/" "$BIN"; then
    echo "error: the release binary still contains a workstation home path" >&2
    exit 1
fi
