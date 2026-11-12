#!/usr/bin/env bash
# 运行 ksl 基准用例.
#
# 每个用例是本目录下的一个 ksl 程序, 文件头的 `# @result` 给出期望输出.
# 脚本先运行一次校验输出, 再用 hyperfine 测量整个进程的墙钟耗时与峰值内存,
# 最后生成 Markdown 报告, 并按需与基线比较.
#
# 用法:
#   bench/run.sh                    测量全部用例
#   bench/run.sh --runs 20          指定测量次数
#   bench/run.sh --warmup 5         指定预热次数
#   bench/run.sh --out 目录         指定结果目录
#   bench/run.sh --baseline 路径    指定基线结果目录或 summary.tsv
#   bench/run.sh --no-baseline      不与上次结果比较
#   bench/run.sh --json             保留 hyperfine 原始 JSON
#
# 环境变量:
#   KSL_BIN  被测二进制, 默认为 target/release/ksl

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(dirname "$here")"
binary="${KSL_BIN:-$root/target/release/ksl}"

usage() {
    cat <<'EOF'
用法: bench/run.sh [选项]

选项:
  --runs N        测量次数, 默认 10
  --warmup N      预热次数, 默认 3
  --out DIR       结果目录, 默认 bench/results/<UTC 时间>
  --baseline 路径 基线结果目录或 summary.tsv, 默认为上一次运行
  --no-baseline   不与上次结果比较
  --json          保留 hyperfine 原始 JSON
  -h, --help      显示本帮助

环境变量:
  KSL_BIN         被测二进制, 默认为 target/release/ksl
EOF
}

runs=10
warmup=3
out=""
baseline=""
no_baseline=0
keep_json=0

while [ $# -gt 0 ]; do
    case "$1" in
        --runs)
            runs="${2:?--runs 需要测量次数}"
            shift 2
            ;;
        --warmup)
            warmup="${2:?--warmup 需要预热次数}"
            shift 2
            ;;
        --out)
            out="${2:?--out 需要结果目录}"
            shift 2
            ;;
        --baseline)
            baseline="${2:?--baseline 需要结果目录}"
            shift 2
            ;;
        --no-baseline)
            no_baseline=1
            shift
            ;;
        --json)
            keep_json=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "未知参数: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [ "$no_baseline" -eq 1 ] && [ -n "$baseline" ]; then
    echo "--baseline 与 --no-baseline 不能同时使用." >&2
    exit 2
fi

for tool in hyperfine jq; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "未找到 $tool, 请先安装." >&2
        exit 1
    fi
done

if [ ! -x "$binary" ]; then
    echo "未找到 release 产物, 先执行 cargo build --release -p ksl-cli" >&2
    exit 1
fi

# 报告顺序, 按运行时子系统排列. 未登记的 .ksl 文件会使脚本失败.
cases=(
    # 启动与调用.
    startup
    call_tail
    call_deep

    # 列表.
    list_build
    list_get
    list_map
    list_fold
    list_filter
    list_sort

    # 字典与集合.
    dict_put
    dict_get
    set

    # Data.
    match

    # 字符串与正则.
    string_words
    string_replace
    string_chars
    regex

    # 环回收与并发.
    gc_closure
    spawn
    channel
    timer
    timeout
)

for file in "$here"/*.ksl; do
    name="$(basename "$file" .ksl)"
    if [[ ! " ${cases[*]} " =~ " ${name} " ]]; then
        echo "基准用例未登记: $name" >&2
        exit 1
    fi
done

if [ -z "$out" ]; then
    out="$here/results/$(date -u +%Y%m%dT%H%M%SZ)"
fi
mkdir -p "$out"

latest_dir="$here/results"
latest_report="$latest_dir/latest.md"
latest_summary="$latest_dir/latest.tsv"
mkdir -p "$latest_dir"

if [ "$no_baseline" -eq 0 ] && [ -z "$baseline" ] && [ -f "$latest_summary" ]; then
    baseline="$latest_summary"
fi
if [ -n "$baseline" ]; then
    if [ -d "$baseline" ]; then
        if [ -f "$baseline/summary.tsv" ]; then
            baseline_summary="$baseline/summary.tsv"
        elif [ -f "$baseline/latest.tsv" ]; then
            baseline_summary="$baseline/latest.tsv"
        else
            echo "基线目录缺少 summary.tsv 或 latest.tsv: $baseline" >&2
            exit 1
        fi
    else
        baseline_summary="$baseline"
    fi
    if [ ! -f "$baseline_summary" ]; then
        echo "基线文件不存在: $baseline_summary" >&2
        exit 1
    fi
fi

if [ "$keep_json" -eq 1 ]; then
    json_dir="$out/json"
    mkdir -p "$json_dir"
    tmp_dir=""
else
    tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/ksl-bench.XXXXXX")"
    json_dir="$tmp_dir"
fi
cleanup() {
    if [ -n "$tmp_dir" ]; then
        rm -rf "$tmp_dir"
    fi
}
trap cleanup EXIT

commit="$(git -C "$root" rev-parse --short HEAD 2>/dev/null || echo 未知)"
if [ -n "$(git -C "$root" status --porcelain 2>/dev/null)" ]; then
    commit="$commit (有未提交改动)"
fi
started="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

printf '二进制: %s\n' "$binary"
printf '提交: %s\n' "$commit"
printf '机器: %s\n' "$(uname -sm)"
printf '测量: %s 次, 预热 %s 次\n\n' "$runs" "$warmup"

summary="$out/summary.tsv"
: > "$summary"

for name in "${cases[@]}"; do
    file="$here/$name.ksl"
    if [ ! -f "$file" ]; then
        echo "缺少基准用例: $name" >&2
        exit 1
    fi
    expected="$(sed -n 's/^# @result //p' "$file")"
    if [ -z "$expected" ]; then
        echo "基准用例缺少 # @result: $name" >&2
        exit 1
    fi
    actual="$("$binary" run "$file")"
    if [ "$actual" != "$expected" ]; then
        printf '基准结果不符: %s\n  期望: %s\n  实际: %s\n' \
            "$name" "$expected" "$actual" >&2
        exit 1
    fi

    printf '测量 %s ...\n' "$name"
    # hyperfine 的命令参数是整串, 由内部按命令行拆分, 路径需自行加引号.
    # -N (--shell=none) 不经 shell 启动, 减少外部干扰.
    command="\"$binary\" run \"$file\""
    hyperfine -N --style none --warmup "$warmup" --runs "$runs" \
        --export-json "$json_dir/$name.json" "$command"

    read -r seconds bytes <<< "$(
        jq -r '
            .results[0].summary
            | "\(.time_wall_clock.median) \(.memory_peak_resident.median // 0)"
        ' "$json_dir/$name.json"
    )"
    printf '%s\t%s\t%s\n' "$name" "$seconds" "$bytes" >> "$summary"
done

# 合并基线; 输出列为 current_seconds, current_bytes, delta.
joined="$out/joined.tsv"
if [ -n "$baseline" ]; then
    awk -F '\t' '
        NR == FNR { old[$1] = $2; next }
        {
            delta = ""
            if ($1 in old && old[$1] > 0) {
                delta = sprintf("%+.1f%%", ($2 - old[$1]) / old[$1] * 100)
            }
            print $0 "\t" delta
        }
    ' "$baseline_summary" "$summary" > "$joined"
else
    awk -F '\t' '{ print $0 "\t" }' "$summary" > "$joined"
fi

report="$out/report.md"
{
    printf '# ksl 基准\n\n'
    printf -- '- 二进制: `%s`\n' "$binary"
    printf -- '- 提交: `%s`\n' "$commit"
    printf -- '- 机器: %s\n' "$(uname -sm)"
    printf -- '- 开始时间: %s\n' "$started"
    printf -- '- 测量: %s 次, 预热 %s 次\n' "$runs" "$warmup"
    if [ -n "$baseline" ]; then
        printf -- '- 基线: `%s`\n' "$baseline"
    fi
    printf '\n## 结果\n\n'
    while IFS=$'\t' read -r name seconds bytes delta; do
        millis="$(awk -v value="$seconds" 'BEGIN { printf "%d", value * 1000 }')"
        mebibytes="$(awk -v value="$bytes" 'BEGIN { printf "%d", value / 1048576 }')"
        if [ -n "$delta" ]; then
            printf -- '- `%s`: %s ms, %s MiB (%s)\n' \
                "$name" "$millis" "$mebibytes" "$delta"
        else
            printf -- '- `%s`: %s ms, %s MiB\n' "$name" "$millis" "$mebibytes"
        fi
    done < "$joined"
} > "$report"

rm -f "$joined"
cp "$report" "$latest_report"
cp "$summary" "$latest_summary"

cat "$report"
printf '\n报告: %s\n' "$report"
printf '最新报告: %s\n' "$latest_report"
if [ "$keep_json" -eq 1 ]; then
    printf '原始 JSON: %s\n' "$json_dir"
fi
