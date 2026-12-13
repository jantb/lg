melt := env("MELT_RS", env("HOME") / "dev/priv/melt.rs")
prefix := env_var_or_default("PREFIX", env_var("HOME") / ".cargo")
bin := "lg"

# check, test, clippy, and formatting checks
default: check test clippy fmt-check

check:
    cargo check --workspace --all-targets

# A test that asks the model fails as against one that is not there; it never
# runs the claude CLI on your login.
test:
    LG_LLM_OFFLINE=1 cargo test --workspace --all-targets

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

build:
    cargo build

release:
    cargo build --release

harness:
    cargo run --bin harness

install:
    #!/bin/bash
    set -eu
    if [[ -f "$HOME/.lg/update" ]]; then
        just _private
    else
        just release
    fi
    just prefix="{{prefix}}" _install

[private]
_private:
    #!/bin/bash
    set -eu
    export LG_LINK_FILE="$HOME/.lg/update"
    if ! [[ "$(cat "$LG_LINK_FILE")" =~ ^https://melt[.]rs/v1/apps/lg/update/[0-9a-fA-F]{64}$ ]]; then
        echo "Invalid private update link in $LG_LINK_FILE" >&2
        exit 1
    fi
    export LG_RELEASE_VERSION="$(date -u +%Y.%m.%d.%H%M%S)"
    cargo build --release --bin lg --features private-release
    codesign --force --sign - --identifier rs.melt.lg target/release/lg
    codesign --verify --strict -R='identifier "rs.melt.lg"' target/release/lg
    test "$(target/release/lg --version)" = "lg $LG_RELEASE_VERSION"

[private]
_install:
    #!/bin/bash
    set -eu
    mkdir -p "{{prefix}}/bin"
    tmp="$(mktemp "{{prefix}}/bin/.lg.XXXXXX")"
    trap 'rm -f "$tmp"' EXIT
    install -m 0755 target/release/lg "$tmp"
    mv -f "$tmp" "{{prefix}}/bin/lg"

[private]
_link:
    #!/bin/bash
    set -eu
    umask 077
    mkdir -p "$HOME/.lg"
    if [[ ! -e "$HOME/.lg/update" ]]; then
        tmp="$(mktemp "$HOME/.lg/link.XXXXXX")"
        trap 'rm -f "$tmp"' EXIT
        just --justfile "{{melt}}/justfile" --working-directory "{{melt}}" library link lg > "$tmp"
        mv "$tmp" "$HOME/.lg/update"
    fi

# Publish the macOS executable to the private library, then install that build.
publish: default _link _private _publish _install

[private]
_publish:
    #!/bin/bash
    set -eu
    version="$(target/release/lg --version)"
    just --justfile "{{melt}}/justfile" --working-directory "{{melt}}" library publish "$PWD/target/release/lg" lg "${version#lg }"

uninstall:
    rm -f {{prefix}}/bin/{{bin}}

clean:
    cargo clean
