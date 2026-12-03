#!/system/bin/sh
# WebUI 守护：webui 进程被系统清掉或崩溃后自动拉起，不再依赖开机只启动一次
MODDIR=${0%/*}
WEBP=8088
[ -f "$MODDIR/webui.conf" ] && . "$MODDIR/webui.conf" && WEBP=${WEBUI_PORT:-8088}
LOG="$MODDIR/webui.log"

while :; do
  if [ -f "$LOG" ]; then
    S=$(wc -c < "$LOG" 2>/dev/null)
    [ -n "$S" ] && [ "$S" -gt 524288 ] && { tail -c 32768 "$LOG" > "$LOG.tmp" && mv -f "$LOG.tmp" "$LOG"; }
  fi
  CF_PORT="$WEBP" "$MODDIR/webui" >> "$LOG" 2>&1
  echo "[$(date '+%Y-%m-%d %H:%M:%S')] webui 退出（code $?），5 秒后重启" >> "$LOG"
  sleep 5
done
