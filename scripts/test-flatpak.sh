#!/usr/bin/bash
# Instalacja i usuwanie przez kod sklepu na sztucznym, lokalnym repozytorium.
# Nic nie pobiera i nie dotyka aplikacji użytkownika: wszystko żyje w katalogu tymczasowym.
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
export FLATPAK_USER_DIR=$T/user FLATPAK_SYSTEM_DIR=$T/system
arch=$(flatpak --default-arch)

mkdir -p "$T/runtime/usr/bin" "$T/runtime/files" "$T/app/files/bin" "$T/app/export" "$FLATPAK_SYSTEM_DIR"
printf '[Runtime]\nname=org.example.Platform\nruntime=org.example.Platform/%s/1\nsdk=org.example.Platform/%s/1\n' "$arch" "$arch" >"$T/runtime/metadata"
echo test >"$T/runtime/usr/bin/marker"
printf '[Application]\nname=org.example.Hello\nruntime=org.example.Platform/%s/1\nsdk=org.example.Platform/%s/1\n' "$arch" "$arch" >"$T/app/metadata"
printf '#!/bin/sh\necho hello\n' >"$T/app/files/bin/hello"
chmod +x "$T/app/files/bin/hello"

flatpak build-export --runtime "$T/repo" "$T/runtime" 1 >/dev/null
flatpak build-export "$T/repo" "$T/app" stable >/dev/null
flatpak build-update-repo "$T/repo" >/dev/null
flatpak --user remote-add --no-gpg-verify test "file://$T/repo"

LSTORE_TEST_REF="app/org.example.Hello/$arch/stable" cargo test --release -- --ignored --nocapture install_and_remove
