#!/bin/sh
# Downloaded with a browser, the package carries macOS's quarantine flag, and Gatekeeper refuses to run the unsigned
# launcher. Clear it, then start. Node.js is downloaded by the launcher itself, which leaves no such flag.
cd "$(dirname "$0")" || exit 1
chmod u+x ./LuckyLillia
xattr -cr ./LuckyLillia 2>/dev/null || true
exec ./LuckyLillia "$@"
