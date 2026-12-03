#!/system/bin/sh
# 切换模块更新源（主：GitHub raw，备：jsDelivr）
MODDIR=${0%/*}
PROP="$MODDIR/module.prop"
CDN="https://cdn.jsdelivr.net/gh/Wowo82/cloudflared-magisk@main/update.json"
RAW="https://raw.githubusercontent.com/Wowo82/cloudflared-magisk/main/update.json"
case "$1" in
  status) grep '^updateJson=' "$PROP"; exit 0 ;;
  github|raw|"") NEW="$RAW" ;;
  jsdelivr|cdn) NEW="$CDN" ;;
  *) echo "用法: $0 [jsdelivr|github|status]"; exit 1 ;;
esac
sed -i "s|^updateJson=.*|updateJson=$NEW|" "$PROP"
echo "更新源已切换: $NEW"
echo "回管理器模块页重新点检查更新即可"
