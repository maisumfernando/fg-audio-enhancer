#!/bin/bash
# Guarda as telas e o registro no ramo "telas", para conferência.
set -e
d="$(cygpath -u "$TEMP")/telas-$RANDOM"; mkdir -p "$d"; cp -r "$1"/* "$d"/; cd "$d"; find . -size +8M -delete
git init -q -b telas; git config user.name Claude; git config user.email noreply@anthropic.com; git add -A; git commit -qm "Telas do teste $GITHUB_RUN_ID"
git push -qf "https://x-access-token:${GH_TOKEN}@github.com/$GITHUB_REPOSITORY" telas
