#!/usr/bin/env sh
# 生成插件源索引（index.yaml）：面板宿主的「源」tab 订阅的就是这份文件。
#
#   ./scripts/index.sh v0.0.1-preview.2
#
# 每个插件的 id / name / version / description 来自它自己的 plugin.json，
# download 与 sha256 来自该 tag 的 Release 资产，所以索引不会和清单漂移。
# 生成结果直接覆盖仓库根目录的 index.yaml —— 提交它，源就算更新了。
set -eu

TAG="${1:?usage: index.sh <release-tag>}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REPO="${REPO:-terrazzo-works/panel-examples}"
BASE="https://github.com/${REPO}/releases/download/${TAG}"
OUT="$ROOT/index.yaml"

json_field() {
    # 极简取值：够读 plugin.json 里那几个扁平字符串字段。
    sed -n "s/^[[:space:]]*\"$2\":[[:space:]]*\"\\(.*\\)\",*[[:space:]]*$/\\1/p" "$1" | head -1
}

: >"$OUT.tmp"
{
    echo "# 由 scripts/index.sh 生成，勿手改。"
    echo "schema: 1"
    echo "name: Terrazzo 示例源"
    echo "plugins:"
} >>"$OUT.tmp"

for dir in "$ROOT"/*/; do
    manifest="$dir/plugin.json"
    [ -f "$manifest" ] || continue

    name="$(basename "$dir")"
    id="$(json_field "$manifest" id)"
    title="$(json_field "$manifest" name)"
    version="$(json_field "$manifest" version)"
    api="$(json_field "$manifest" api_version)"
    description="$(json_field "$manifest" description)"
    asset="${name}-${TAG}.tar.gz"

    sha="$(curl -fsSL "${BASE}/${asset}.sha256" | awk '{print $1}')"
    [ -n "$sha" ] || { echo "no checksum for ${asset} (tag ${TAG}?)" >&2; exit 1; }

    {
        echo "  - id: ${id}"
        echo "    name: \"${title}\""
        echo "    version: ${version}"
        echo "    api_version: \"${api}\""
        echo "    description: \"${description}\""
        echo "    download: ${BASE}/${asset}"
        echo "    sha256: ${sha}"
    } >>"$OUT.tmp"
done

mv "$OUT.tmp" "$OUT"
echo "wrote $OUT for $TAG"
