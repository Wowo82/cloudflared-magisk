#!/system/bin/sh
# 根据 forward.txt 生成 rinetd.conf，并启动 / 重载 rinetd
case "$0" in
  */*) MODDIR=${0%/*} ;;
  *)   MODDIR=$(pwd) ;;
esac
BIN="$MODDIR/rinetd"
SRC="$MODDIR/forward.txt"
CONF="$MODDIR/rinetd.conf"
LOG="$MODDIR/forward.log"

build_conf() {
  {
    echo "# 由 forward.sh 依据 forward.txt 生成，改这里无效"
    echo "logfile $LOG"
    grep -v '^[[:space:]]*#' "$SRC" 2>/dev/null | while IFS='|' read -r lp uh uport; do
      lp=$(printf '%s' "$lp" | tr -d ' \t\r')
      uh=$(printf '%s' "$uh" | tr -d ' \t\r')
      uport=$(printf '%s' "$uport" | tr -d ' \t\r')
      [ -z "$lp" ] && continue
      if [ -z "$uport" ]; then
        case "$uh" in
          *:*) uport=${uh##*:}; uh=${uh%:*} ;;
          *)   uport=$lp ;;
        esac
      fi
      [ -z "$uh" ] && uh=127.0.0.1
      [ -z "$uport" ] && uport=$lp
      echo "127.0.0.1 $lp $uh $uport"
    done
  } > "$CONF"
}

stop_all() {
  P=$(pidof rinetd 2>/dev/null)
  [ -n "$P" ] && kill $P 2>/dev/null
  sleep 1
}

restart() {
  build_conf
  # 直接重启，别赌 SIGHUP 一定重载配置
  P=$(pidof rinetd 2>/dev/null)
  [ -n "$P" ] && kill $P 2>/dev/null
  sleep 1
  if grep -q '^127\.0\.0\.1 ' "$CONF" 2>/dev/null; then
    "$BIN" -c "$CONF" >/dev/null 2>&1
    sleep 1
    if [ -z "$(pidof rinetd 2>/dev/null)" ]; then
      echo "[$(date '+%Y-%m-%d %H:%M:%S')] rinetd 没起来：多半是某个端口已被本机服务占用" >> "$MODDIR/cloudflared.log"
    fi
  fi
  echo "[$(date '+%Y-%m-%d %H:%M:%S')] forward restart, rules=$(grep -c '^[0-9]' "$SRC" 2>/dev/null)" >> "$MODDIR/cloudflared.log"
}

case "${1:-restart}" in
  build)   build_conf ;;
  stop)    stop_all ;;
  *)       restart ;;
esac
