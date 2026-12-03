#!/bin/sh
# 打包模块 + 生成 update.json（配合 GitHub Release / 自建静态站）
# 用法：ZIP_URL=https://.../cloudflared-magisk.zip [CHANGELOG_URL=https://...] ./release.sh
set -e
cd "$(dirname "$0")/cloudflared-magisk"

VER=$(sed -n 's/^version=//p' module.prop | head -n1)
CODE=$(sed -n 's/^versionCode=//p' module.prop | head -n1)
ZIP=../cloudflared-magisk.zip

rm -f "$ZIP"
if [ -f token.txt ] && [ "${ALLOW_TOKEN:-0}" != "1" ]; then
  echo "!! 发现 token.txt：发布包默认排除它（要带 token 打给自己用，设 ALLOW_TOKEN=1）"
  zip -r9 "$ZIP" . -x '*.DS_Store' -x 'token.txt' >/dev/null
else
  zip -r9 "$ZIP" . -x '*.DS_Store' >/dev/null
fi
SHA=$(sha256sum "$ZIP" | cut -d' ' -f1)
SIZE=$(wc -c < "$ZIP")

: "${ZIP_URL:?请设置 ZIP_URL（这个 zip 的公网下载地址）}"
CHANGELOG_URL=${CHANGELOG_URL:-}

cat > ../update.json <<JSON
{
  "version": "$VER",
  "versionCode": $CODE,
  "zipUrl": "$ZIP_URL",
  "changelog": "$CHANGELOG_URL"
}
JSON

echo "version   : $VER ($CODE)"
echo "zip       : $ZIP  ${SIZE}B"
echo "sha256    : $SHA"
echo "update.json 已生成："
cat ../update.json
echo
echo "下一步：把 zip 传到 Release（或静态目录），把 update.json 放到 module.prop 里 updateJson 指向的地址。"
echo "如果这份 zip 要公开：README.md 里别写自己的域名，token.txt 应已被排除。"
