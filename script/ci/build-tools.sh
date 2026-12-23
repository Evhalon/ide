# Sourced by build-binaries. Puts rustup and cmake in PATH: the installed ones, or copies downloaded
# into the checkout, which the CI node deletes after the build. Nothing is installed on the node.
tools="$root/.build-tools"
rustup_version=1.28.2
cmake_version=4.1.2
cmake_sha256=3be85f5b999e327b1ac7d804cbc9acd767059e9f603c42ec2765f6ab68fbd367

download() {
    local url="$1" sha256="$2" output="$3"
    echo "Downloading $url"
    curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$output" "$url"
    echo "$sha256  $output" | shasum -a 256 -c -
}

if ! command -v rustup >/dev/null; then
    mkdir -p "$tools"
    export RUSTUP_HOME="$tools/rustup" CARGO_HOME="$tools/cargo"
    case "$(uname -m)" in
        arm64) host=aarch64-apple-darwin sha256=20ef5516c31b1ac2290084199ba77dbbcaa1406c45c1d978ca68558ef5964ef5 ;;
        *) host=x86_64-apple-darwin sha256=9c331076f62b4d0edeae63d9d1c9442d5fe39b37b05025ec8d41c5ed35486496 ;;
    esac
    download "https://static.rust-lang.org/rustup/archive/$rustup_version/$host/rustup-init" \
        "$sha256" "$tools/rustup-init"
    chmod +x "$tools/rustup-init"
    # The variable also skips the editor tools and the extra targets listed in rust-toolchain.toml.
    RUSTUP_TOOLCHAIN="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$root/rust-toolchain.toml")"
    export RUSTUP_TOOLCHAIN
    "$tools/rustup-init" -y --no-modify-path --profile minimal --default-toolchain "$RUSTUP_TOOLCHAIN"
    export PATH="$CARGO_HOME/bin:$PATH"
fi

if ! command -v cmake >/dev/null; then
    mkdir -p "$tools"
    name="cmake-$cmake_version-macos-universal"
    download "https://github.com/Kitware/CMake/releases/download/v$cmake_version/$name.tar.gz" \
        "$cmake_sha256" "$tools/cmake.tar.gz"
    tar -xzf "$tools/cmake.tar.gz" -C "$tools"
    export PATH="$tools/$name/CMake.app/Contents/bin:$PATH"
fi
