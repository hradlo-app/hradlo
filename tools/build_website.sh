#!/bin/sh
# Builds the website into target/book: tools/build_website.sh [path/to/mdbook]
# English goes first, it empties the folder. The first page of each language is its index.html.
set -e
cd "$(dirname "$0")/.."
for book in docs docs/cs docs/de; do "${1:-mdbook}" build "$book"; done
