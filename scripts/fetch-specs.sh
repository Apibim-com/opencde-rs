#!/bin/sh
# Downloads the openCDE specifications for `cargo test --test conformance -- --ignored`.
# They are not part of this repository because of their licenses.
set -eu

cd "$(dirname "$0")/.."

fetch() {
    directory="specs/$1"
    if [ "$(cat "$directory/COMMIT" 2>/dev/null)" = "$2" ]; then
        return
    fi
    mkdir -p "$directory"
    curl --fail --silent --show-error --location --retry 3 \
        "https://codeload.github.com/buildingSMART/$1/tar.gz/$2" |
        tar --extract --gzip --strip-components=1 --directory "$directory"
    echo "$2" >"$directory/COMMIT"
}

fetch foundation-API 2c552eae435d575f1df7c11ff9ea19e3d2a324ce
fetch documents-API 938bd7636e094c2dc3c65ad6dae846ac3c7b6a9b
fetch BCF-API 701e5ceb3548b2feec73f4ec56f5a1d6112bd16f
