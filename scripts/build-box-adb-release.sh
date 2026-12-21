#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/share/android-commandlinetools}}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}"
platform="$sdk/platforms/android-34/android.jar"
build_tools="$sdk/build-tools/34.0.0"
build_host="$(rustc -vV | awk '/^host:/ { print $2 }')"
release_target="${1:-$build_host}"
case "$release_target" in
    macos-universal) targets=(x86_64-apple-darwin aarch64-apple-darwin); platform_name=macos-universal ;;
    x86_64-apple-darwin) targets=("$release_target"); platform_name=macos-x86_64 ;;
    aarch64-apple-darwin) targets=("$release_target"); platform_name=macos-arm64 ;;
    x86_64-unknown-linux-gnu) targets=("$release_target"); platform_name=linux-x86_64 ;;
    x86_64-pc-windows-gnu) targets=("$release_target"); platform_name=windows-x86_64 ;;
    *) echo "Unsupported box-adb release target: $release_target" >&2; exit 2 ;;
esac

case "$(uname -s)" in
    Darwin) ndk_host=darwin-x86_64 ;;
    Linux) ndk_host=linux-x86_64 ;;
    MINGW*|MSYS*) ndk_host=windows-x86_64 ;;
    *) echo "Unsupported Android NDK host" >&2; exit 2 ;;
esac
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER:-$ndk/toolchains/llvm/prebuilt/$ndk_host/bin/aarch64-linux-android34-clang}"
ndk_bin="$ndk/toolchains/llvm/prebuilt/$ndk_host/bin"
work="$(mktemp -d "${TMPDIR:-/tmp}/box-adb-release.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/java" "$work/agent"
mkdir -p "${CARGO_TARGET_DIR:-$root/target}"
export CARGO_TARGET_DIR="$(cd "${CARGO_TARGET_DIR:-$root/target}" && pwd)"

cargo build --locked --release --target aarch64-linux-android -p box-agent
"$ndk_bin/llvm-strip" --strip-all -o "$work/agent/libbox_agent.so" \
    "$CARGO_TARGET_DIR/aarch64-linux-android/release/libbox_agent.so"
javac --release 8 -Xlint:-options -classpath "$platform" -d "$work/java" \
    android-shim/src/com/bizbox/boxagent/Server.java
jar cf "$work/classes.jar" -C "$work/java" .
"$build_tools/d8" --min-api 28 --lib "$platform" --output "$work/agent" "$work/classes.jar"

agent_id="$(python3 - "$work/agent" <<'PY'
from hashlib import sha256
from pathlib import Path
import sys

root = Path(sys.argv[1])
bundle = sha256()
for name in ("classes.dex", "libbox_agent.so"):
    content = (root / name).read_bytes()
    bundle.update(len(content).to_bytes(8, "big"))
    bundle.update(content)
print(bundle.hexdigest()[:24])
PY
)"
printf '%s\n' "$agent_id" > "$work/agent/agent-id"
"$build_tools/dexdump" "$work/agent/classes.dex" > "$work/dex.txt"
grep -Fq 'Lcom/bizbox/boxagent/Server;' "$work/dex.txt"
"$ndk_bin/llvm-nm" -D --defined-only "$work/agent/libbox_agent.so" > "$work/jni.txt"
grep -Fq 'Java_com_bizbox_boxagent_Server_nativeStartServer' "$work/jni.txt"

agent_dir="$CARGO_TARGET_DIR/box-adb-release/agents/$agent_id"
mkdir -p "$agent_dir"
for artifact in classes.dex libbox_agent.so agent-id; do
    if ! cmp -s "$work/agent/$artifact" "$agent_dir/$artifact"; then
        cp "$work/agent/$artifact" "$agent_dir/.$artifact-$$"
        mv -f "$agent_dir/.$artifact-$$" "$agent_dir/$artifact"
    fi
done
# Compatibility alias for one release: older tooling expects the pre-rename name.
ln -sfn libbox_agent.so "$agent_dir/libbox_device_agent.so"
export BOX_ADB_AGENT_DIR="$agent_dir"

version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c \
    'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "box-cli"))')"
package="box-adb-$version-$platform_name"
mkdir -p "$work/$package"
dest="$work/$package"
exe=box-adb
mirror_exe=box-mirror
if [[ "$platform_name" == windows-* ]]; then
    exe=box-adb.exe
    mirror_exe=box-mirror.exe
fi
host_binaries=()
mirror_binaries=()
for target in "${targets[@]}"; do
    if [[ "$target" == "$build_host" && -z "${CARGO_BUILD_TARGET:-}" ]]; then
        cargo build --locked --release -p box-cli --bin box-adb -p box-mirror --bin box-mirror
        host_binaries+=("$CARGO_TARGET_DIR/release/$exe")
        mirror_binaries+=("$CARGO_TARGET_DIR/release/$mirror_exe")
    else
        cargo build --locked --release --target "$target" -p box-cli --bin box-adb -p box-mirror --bin box-mirror
        host_binaries+=("$CARGO_TARGET_DIR/$target/release/$exe")
        mirror_binaries+=("$CARGO_TARGET_DIR/$target/release/$mirror_exe")
    fi
done
if [[ "$release_target" == macos-universal ]]; then
    lipo -create "${host_binaries[@]}" -output "$dest/$exe"
    lipo -create "${mirror_binaries[@]}" -output "$dest/$mirror_exe"
else
    cp "${host_binaries[0]}" "$dest/$exe"
    cp "${mirror_binaries[0]}" "$dest/$mirror_exe"
fi
chmod 0755 "$dest/$exe" "$dest/$mirror_exe"
if [[ "$platform_name" == macos-* ]]; then
    codesign --force --sign "${BOX_ADB_CODE_SIGN_IDENTITY:--}" "$dest/$exe" "$dest/$mirror_exe"
    codesign --verify --strict "$dest/$exe" "$dest/$mirror_exe"
fi
cp LICENSE NOTICE README.md docs/vi/README.vi.md docs/CLI_MATRIX.md docs/BENCHMARK.md docs/vi/BENCHMARK.vi.md "$dest/"
{
    printf 'box-adb %s\nHost: %s\nAgent: %s (Android ARM64)\n' "$version" "$release_target" "$agent_id"
    printf 'Git: %s\n' "$(git rev-parse HEAD)"
    if [[ -n "$(git status --porcelain)" ]]; then printf 'Source: working tree with local changes\n'; fi
    rustc --version
    cargo --version
    if [[ "$platform_name" == macos-* ]]; then
        printf 'macOS signing identity: %s\n' "${BOX_ADB_CODE_SIGN_IDENTITY:-ad-hoc}"
    fi
} > "$dest/BUILD_INFO.txt"

python3 - "$dest" "$root/dist" "$exe" <<'PY'
from hashlib import sha256
from pathlib import Path
import os
import sys
import tarfile
import tempfile
import zipfile

package, output = map(Path, sys.argv[1:3])
bundle_name = package.name + (".zip" if sys.argv[3].endswith(".exe") else ".tar.gz")
output.mkdir(exist_ok=True)
files = sorted(package.iterdir())
(package / "SHA256SUMS").write_text(
    "".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in files)
)
with tempfile.TemporaryDirectory(dir=output) as temp:
    archive = Path(temp) / bundle_name
    if archive.name.endswith(".zip"):
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
            for item in sorted(package.iterdir()):
                bundle.write(item, f"{package.name}/{item.name}")
    else:
        with tarfile.open(archive, "w:gz") as bundle:
            bundle.add(package, arcname=package.name)
    sums = Path(temp) / "SHA256SUMS"
    sums.write_text(f"{sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n")
    os.replace(archive, output / bundle_name)
    os.replace(sums, output / f"{bundle_name}.sha256")
print(output / bundle_name)
PY
