#!/bin/sh
# Prints a hash of the third-party dependencies only, so a version bump of
# this project (which edits Cargo.lock and package-lock.json) keeps the cache key.
# - Cargo.lock: drop [[package]] blocks with no "source" (our own crates).
# - package-lock.json: drop "version" lines; the "resolved" URLs still carry
#   every dependency's version, so a real dependency change still shows.
set -eu
{
  awk '
    /^\[\[package\]\]/ { if (blk != "" && keep) printf "%s", blk; blk = ""; keep = 0 }
    { blk = blk $0 "\n" }
    /^source = / { keep = 1 }
    END { if (keep) printf "%s", blk }
  ' Cargo.lock
  grep -v '^ *"version": ' app/package-lock.json
} | sha256sum | cut -c1-16
