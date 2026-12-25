#!/bin/sh
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
set -- -swift-version 6 -warnings-as-errors -target "$(uname -m)-apple-macosx15.0" -module-cache-path "$work/cache"
xcrun swiftc "$@" -application-extension -typecheck Policy.swift Provider.swift
xcrun swiftc "$@" -D SYNTHETIC_PROVIDER_TEST Policy.swift Checks.swift -o "$work/check"
"$work/check"
