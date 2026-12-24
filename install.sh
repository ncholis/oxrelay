#!/bin/sh
# Install oxrelay on macOS or Linux:
#   curl -fsSL https://raw.githubusercontent.com/oxcorp-id/oxrelay/main/install.sh | sh
# Optional: OXRELAY_VERSION=2.0.0-rc.2, OXRELAY_INSTALL_DIR=/path
set -eu

fail() { echo "oxrelay: $1" >&2; exit 1; }

# The function keeps a partly downloaded script from running
main() {
    releases="https://github.com/oxcorp-id/oxrelay/releases"
    case "$(uname -s)-$(uname -m)" in
        Darwin-arm64) host=aarch64-apple-darwin ;;
        Linux-x86_64) host=x86_64-unknown-linux-gnu ;;
        *) fail "no ready-made build for $(uname -s) $(uname -m). With Rust installed, use: cargo install oxrelay --version 2.0.0-rc.2 --locked" ;;
    esac

    version="${OXRELAY_VERSION:-}"
    if [ -z "$version" ]; then
        # shortcut: takes the newest release including previews, use /releases/latest once 2.0.0 is stable
        newest=$(curl -fsSL "https://api.github.com/repos/oxcorp-id/oxrelay/releases?per_page=1") || fail "could not read the release list"
        version=$(printf '%s\n' "$newest" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)
    fi
    version="${version#v}"
    case "$version" in
        [0-9]*.[0-9]*.[0-9]*) ;;
        *) fail "unexpected version '$version'" ;;
    esac
    case "$version" in *[!0-9A-Za-z.-]*) fail "unexpected version '$version'" ;; esac

    dir="${OXRELAY_INSTALL_DIR:-$HOME/.local/bin}"
    stem="oxrelay-$version-$host"
    temp=$(mktemp -d)
    trap 'rm -rf "$temp"' EXIT
    echo "Downloading oxrelay $version"
    curl -fsSL "$releases/download/v$version/$stem.tar.gz" -o "$temp/$stem.tar.gz" || fail "download failed"
    curl -fsSL "$releases/download/v$version/$stem.tar.gz.sha256" -o "$temp/sum" || fail "checksum download failed"
    expected=$(cut -d ' ' -f 1 "$temp/sum")
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$temp/$stem.tar.gz" | cut -d ' ' -f 1)
    else
        actual=$(shasum -a 256 "$temp/$stem.tar.gz" | cut -d ' ' -f 1)
    fi
    [ -n "$actual" ] && [ "$expected" = "$actual" ] || fail "checksum mismatch, nothing was installed"
    tar xzf "$temp/$stem.tar.gz" -C "$temp"
    [ "$("$temp/$stem/oxrelay" --version)" = "oxrelay $version" ] || fail "the downloaded program did not run, nothing was installed"

    mkdir -p "$dir"
    # Copy next to the target first, so the final rename also works while oxrelay is running
    cp "$temp/$stem/oxrelay" "$dir/.oxrelay-new"
    chmod 755 "$dir/.oxrelay-new"
    mv -f "$dir/.oxrelay-new" "$dir/oxrelay"
    echo "Installed oxrelay $version at $dir/oxrelay"

    found=$(command -v oxrelay || true)
    if [ -z "$found" ]; then
        echo "Add this line to your shell profile, then restart open terminals and assistants:"
        echo "  export PATH=\"$dir:\$PATH\""
    elif [ "$found" != "$dir/oxrelay" ]; then
        echo "Note: another oxrelay comes first on your PATH: $found"
    fi
}

main
