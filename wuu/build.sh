#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p bin
cp ../extensions/tools.json bin/tools.json
go build -trimpath -o bin/personal-wuu ./cmd/personal-wuu
