#!/usr/bin/env bash

build_shanti() {
    local jobs="${SHANTI_BUILD_JOBS:-2}"

    [[ "$jobs" =~ ^[1-9][0-9]*$ ]] ||
        die "SHANTI_BUILD_JOBS must be a positive integer."

    export OBK_JOBS="$jobs"

    run_builder '
        set -Eeuo pipefail

        if [[ "$(id -u)" -eq 0 ]]; then
            sudo_cmd=""
        else
            command -v sudo >/dev/null 2>&1 ||
                { echo "sudo is required inside the build environment." >&2; exit 1; }
            sudo_cmd=sudo
        fi

        deps_stamp="/var/lib/shanti-builder/deps-v5-cargo"

        if [[ ! -f "$deps_stamp" ]]; then
            if command -v apt-get >/dev/null 2>&1; then
                export DEBIAN_FRONTEND=noninteractive
                $sudo_cmd apt-get update
                $sudo_cmd apt-get install -y --no-install-recommends \
                    pkg-config rustc cargo libzstd-dev \
                    libibus-1.0-dev libxkbcommon-dev \
                    ca-certificates curl

                $sudo_cmd update-ca-certificates

            elif command -v dnf >/dev/null 2>&1; then
                $sudo_cmd dnf install -y \
                    rust cargo pkgconf-pkg-config libzstd-devel \
                    ibus-devel libxkbcommon-devel ca-certificates curl

                if command -v update-ca-trust >/dev/null 2>&1; then
                    $sudo_cmd update-ca-trust
                fi
            else
                echo "Unsupported package manager in build environment." >&2
                exit 1
            fi

            $sudo_cmd mkdir -p "$(dirname "$deps_stamp")"
            $sudo_cmd touch "$deps_stamp"
        fi

        if [[ -f /etc/ssl/certs/ca-certificates.crt ]]; then
            ca_bundle=/etc/ssl/certs/ca-certificates.crt
        elif [[ -f /etc/pki/tls/certs/ca-bundle.crt ]]; then
            ca_bundle=/etc/pki/tls/certs/ca-bundle.crt
        else
            echo "A system CA certificate bundle was not found in the build environment." >&2
            exit 1
        fi

        export SSL_CERT_FILE="$ca_bundle"
        export CARGO_HTTP_CAINFO="$ca_bundle"

        source_dir="$OBK_WORKSPACE"
        build_dir="$OBK_BUILD"
        stage_dir="$OBK_STAGE"

        [[ "$stage_dir" == /* && "$stage_dir" != "/" && -d "$stage_dir" && ! -L "$stage_dir" ]] || {
            echo "Refusing to use an invalid staging directory: $stage_dir" >&2
            exit 1
        }

        if [[ -n "$(find "$stage_dir" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
            echo "Staging directory is not empty: $stage_dir" >&2
            echo "No files were removed. Start a new build so a fresh staging directory is created." >&2
            exit 1
        fi

        mkdir -p "$build_dir"
        export CARGO_TARGET_DIR="$build_dir/cargo-target"
        export SHANTI_VERSION="$(cat "$source_dir/version.txt")"

        cargo build --locked --release \
            --manifest-path "$source_dir/crates/shanti-ibus/Cargo.toml"
        cargo build --locked --release \
            --manifest-path "$source_dir/crates/shanti-gui/Cargo.toml"

        prefix="$stage_dir$HOME/.local"
        install -Dm755 "$CARGO_TARGET_DIR/release/ibus-engine-shanti" \
            "$prefix/libexec/ibus-engine-shanti"
        install -Dm755 "$CARGO_TARGET_DIR/release/shanti-gui-rust" \
            "$prefix/bin/shanti-gui"

        # Data files: mirrors the retired src/engine/common and
        # src/engine/ibus install rules.
        install -Dm644 "$source_dir/data/32.png" \
            "$prefix/share/shanti-keyboard/icons/Shanti-Keyboard.png"
        install -Dm644 "$source_dir/data/1024.png" \
            "$prefix/share/pixmaps/shanti-keyboard.png"
        for size in 16 24 32 48 64 128 512 1024; do
            install -Dm644 "$source_dir/data/$size.png" \
                "$prefix/share/icons/hicolor/${size}x${size}/apps/shanti-keyboard.png"
        done

        install -d "$prefix/share/applications"
        sed -e "s#@BIN_DIR@#$prefix/bin#g" \
            "$source_dir/data/shanti-keyboard.desktop.in" \
            > "$prefix/share/applications/shanti-keyboard.desktop"
        install -Dm644 "$source_dir/data/org.shanti.ShantiKeyboard.metainfo.xml" \
            "$prefix/share/metainfo/org.shanti.ShantiKeyboard.metainfo.xml"

        install -d "$prefix/share/shanti-keyboard/layouts" \
            "$prefix/share/shanti-keyboard/data"
        for layout in avrophonetic.json Avro_Easy.json Borno.json \
            Munir_Optima.json National_Jatiya.json Probhat.json \
            UniBijoy.json khipro.json; do
            install -m644 "$source_dir/data/$layout" \
                "$prefix/share/shanti-keyboard/layouts/"
        done
        install -m644 "$source_dir/src/engine/riti/data/autocorrect.json" \
            "$prefix/share/shanti-keyboard/data/autocorrect.json"
        install -m644 "$source_dir/data/dictionary.json" \
            "$source_dir/data/suffix.json" \
            "$source_dir/data/regex.json" \
            "$prefix/share/shanti-keyboard/data/"

        install -d "$prefix/share/ibus/component"
        sed -e "s#@LIBEXECDIR@#$prefix/libexec#g" \
            -e "s#@PROJECT_VERSION@#$SHANTI_VERSION#g" \
            -e "s#@PROJECT_DATADIR@#$prefix/share#g" \
            "$source_dir/data/shanti.xml.in" \
            > "$prefix/share/ibus/component/shanti.xml"

        "$source_dir/tools/portable/bundle-runtime.sh" \
            "$runtime_lib_dir" \
            "$runtime_plugin_dir" \
            "$stage_dir"
    '
}