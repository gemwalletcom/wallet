#!/usr/bin/env bash
set -euo pipefail

LC_ALL=C awk '
    { print; fflush() }
    /^\/[^:]*\/Submodules\// { next }
    /^(\/.*: |[a-z]+: )?warning: / { found = 1 }
    END {
        if (found) {
            print "error: The build has warnings, fix every one listed above outside Submodules"
            exit 1
        }
    }
'
