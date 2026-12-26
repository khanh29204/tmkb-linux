#!/bin/sh
# Prints a hash of the third-party dependencies only, so a version bump of
# this project (which edits Cargo.lock) keeps the cache key: [[package]]
# blocks with no "source" (our own crates) are left out.
set -eu
awk '
  /^\[\[package\]\]/ { if (blk != "" && keep) printf "%s", blk; blk = ""; keep = 0 }
  { blk = blk $0 "\n" }
  /^source = / { keep = 1 }
  END { if (keep) printf "%s", blk }
' Cargo.lock | sha256sum | cut -c1-16
