#!/system/bin/sh
# 保持唤醒：防止系统休眠 / Doze 把 cloudflared、网关、面板一起掐掉
# 用法: keepawake.sh on|off|status|daemon
MODDIR=${0%/*}
CONF="$MODDIR/webui.conf"
KEEP=1
KEEP_SCREEN=0
[ -f "$CONF" ] && . "$CONF" && KEEP=${KEEP_AWAKE:-1} && KEEP_SCREEN=${KEEP_SCREEN:-0}

NAME=cloudflared_keepawake
WL=/sys/power/wake_lock
WU=/sys/power/wake_unlock
LOG="$MODDIR/keepawake.log"

log() { echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*" >> "$LOG"; }
rotate() {
  [ -f "$LOG" ] || return 0
  S=$(wc -c < "$LOG" 2>/dev/null); [ -z "$S" ] && return 0
  [ "$S" -gt 65536 ] && { tail -c 8192 "$LOG" > "$LOG.tmp" && mv -f "$LOG.tmp" "$LOG"; }
}

hold() {
  [ -w "$WL" ] || return 1
  grep -q "$NAME" "$WL" 2>/dev/null && return 0
  echo "$NAME" > "$WL" 2>/dev/null
}
release() { [ -w "$WU" ] && echo "$NAME" > "$WU" 2>/dev/null; return 0; }

apply() {
  if hold; then HOLD=1; else HOLD=0; fi
  # 关 Doze：打盹时会断网、defer 后台任务
  dumpsys deviceidle disable >/dev/null 2>&1
  if [ "$KEEP_SCREEN" = "1" ]; then svc power stayon true >/dev/null 2>&1; fi
  return 0
}

case "$1" in
  on)
    apply
    log "开启：wakelock=$HOLD screen=$KEEP_SCREEN doze=off"
    echo "保持唤醒已开启（内核 wakelock: $([ "$HOLD" = "1" ] && echo 已持有 || echo 不可用，已关 Doze)）"
    ;;
  off)
    release
    dumpsys deviceidle enable >/dev/null 2>&1
    svc power stayon false >/dev/null 2>&1
    log "关闭：wakelock 已释放，Doze 恢复"
    echo "保持唤醒已关闭"
    ;;
  status)
    echo "配置 KEEP_AWAKE=$KEEP  KEEP_SCREEN=$KEEP_SCREEN"
    if [ -r "$WL" ]; then
      grep -q "$NAME" "$WL" && echo "内核 wakelock: 已持有" || echo "内核 wakelock: 未持有"
    else
      echo "内核 wakelock: 设备不支持"
    fi
    D=$(dumpsys deviceidle 2>/dev/null | grep -m1 -o 'mEnabled=[a-z]*')
    echo "Doze: ${D:-未知}（mEnabled=false 表示已关闭）"
    echo "充电常亮: $(dumpsys power 2>/dev/null | grep -m1 -o 'mStayOn=[a-z]*' | cut -d= -f2)"
    ;;
  daemon)
    [ "$KEEP" = "1" ] || { echo "KEEP_AWAKE=0，不启用"; exit 0; }
    log "守护启动 pid $$"
    LAST=""
    while :; do
      rotate
      if hold; then H=1; else H=0; fi
      dumpsys deviceidle disable >/dev/null 2>&1
      [ "$KEEP_SCREEN" = "1" ] && svc power stayon true >/dev/null 2>&1
      [ "$H$KEEP_SCREEN" != "$LAST" ] && { log "状态 wakelock=$H screen=$KEEP_SCREEN"; LAST="$H$KEEP_SCREEN"; }
      sleep 60
    done
    ;;
  *)
    echo "用法: $0 on|off|status|daemon"; exit 1
    ;;
esac
