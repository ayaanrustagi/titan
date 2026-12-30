#!/bin/sh
# Builds the tool that draws the desktop pictures. Usage: build.sh <where the program goes>
cd "$(dirname "$0")" || exit 1
xcrun swiftc -parse-as-library -Onone -swift-version 6 -target arm64-apple-macosx27.0 -o "$1" ./*.swift
