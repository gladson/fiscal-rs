#!/bin/sh
# Cria a tag v$1 no commit $2 e a release do GitHub. O que já existe no commit
# certo é mantido; uma tag em outro commit é erro e nunca é movida.
set -eu
version=${1:?version required}
sha=${2:?release SHA required}
tag="v$version"
refs=$(git ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}")
# A linha `^{}` traz o commit de uma tag anotada; a leve só tem a primeira.
existing=$(printf '%s\n' "$refs" | awk 'NF { sha = $1; if ($2 ~ /\^\{\}$/) { print sha; found = 1; exit } } END { if (!found) print sha }')
if [ -z "$existing" ]; then
  git tag -f -a "$tag" -m "Release $tag" "$sha"
  git push origin "refs/tags/$tag"
elif [ "$existing" = "$sha" ]; then
  echo "tag already exists: $tag -> $sha"
else
  echo "tag $tag points to $existing, expected $sha" >&2; exit 1
fi
if gh release view "$tag" >/dev/null 2>&1; then
  echo "release already exists: $tag"
else
  gh release create "$tag" --verify-tag --generate-notes
fi
