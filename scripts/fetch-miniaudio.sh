#!/usr/bin/env bash
# 下载固定版本的 miniaudio 与 stb_vorbis.
#
# 源文件位于被忽略的 vendor 目录; 本地首次构建前运行一次, CI 在构建前运行.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

version="0.11.26"
vendor="crates/ksl-miniaudio-sys/vendor"

hash_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

fetch() {
    local name="$1"
    local url="$2"
    local sha256="$3"
    local dest="$4"

    if [[ -f "$dest" ]] && [[ "$(hash_file "$dest")" == "$sha256" ]]; then
        echo "${name} 已就绪"
        return
    fi

    if ! command -v curl >/dev/null 2>&1; then
        echo "缺少 curl, 无法下载 ${name}" >&2
        exit 1
    fi

    mkdir -p "$(dirname "$dest")"
    local tmp="${dest}.tmp"
    echo "下载 ${name}..."
    if ! curl -fsSL "$url" -o "$tmp"; then
        rm -f "$tmp"
        echo "下载 ${name} 失败" >&2
        exit 1
    fi

    local actual
    actual="$(hash_file "$tmp")"
    if [[ "$actual" != "$sha256" ]]; then
        echo "${name} 校验失败: 期望 $sha256, 实际 $actual" >&2
        rm -f "$tmp"
        exit 1
    fi

    mv "$tmp" "$dest"
    chmod 0644 "$dest"
    echo "已写入 $dest"
}

fetch "miniaudio ${version}" \
    "https://raw.githubusercontent.com/mackron/miniaudio/${version}/miniaudio.h" \
    "6b376c7fbb1352ba1e0e432ab66069b335ea9405e45cb6c30b97ef0f3c9c3e0e" \
    "${vendor}/miniaudio.h"

fetch "stb_vorbis" \
    "https://raw.githubusercontent.com/mackron/miniaudio/${version}/extras/stb_vorbis.c" \
    "4c7cb2ff1f7011e9d67950446b7eb9ca044f2e464d76bfbb0b84dd2e23e65636" \
    "${vendor}/stb_vorbis.c"
