#!/system/bin/sh
# Magisk late_start service 脚本：开机拉起 cloudflared，异常退出自动重连
MODDIR=${0%/*}
BIN="$MODDIR/cloudflared"
TOKEN_FILE="$MODDIR/token.txt"
LOG="$MODDIR/cloudflared.log"
START_TS="$MODDIR/start.ts"

export HOME=/data/local/tmp
mkdir -p "$HOME" 2>/dev/null

log() {
  echo "[$(date '+%Y-%m-%d %H:%M:%S')] $*" >> "$LOG"
}

# 日志超过 2MB 就只保留最后 200KB，避免无限增长
rotate_log() {
  [ -f "$LOG" ] || return 0
  SIZE=$(wc -c < "$LOG" 2>/dev/null)
  [ -z "$SIZE" ] && return 0
  if [ "$SIZE" -gt 2097152 ]; then
    tail -c 204800 "$LOG" > "$LOG.tmp" 2>/dev/null && mv -f "$LOG.tmp" "$LOG"
  fi
}

# 等到开机完成，避免和系统启动抢资源
i=0
while [ "$(getprop sys.boot_completed)" != "1" ] && [ $i -lt 300 ]; do
  sleep 2
  i=$((i + 1))
done
sleep 5

log "===== 模块启动，版本 $("$BIN" --version 2>&1 | tr -d '\n') ====="

# 等待网络可用（没有 ping 就跳过，交给 cloudflared 自己重试）
if command -v ping >/dev/null 2>&1; then
  until ping -c1 -W1 223.5.5.5 >/dev/null 2>&1; do sleep 5; done
fi

# 启动 WebUI（Rust，只读公网入口页）
pkill -f "$MODDIR/webui.sh" 2>/dev/null
pkill -f "busybox httpd" 2>/dev/null
pkill -f "$MODDIR/webui-daemon.sh" 2>/dev/null
P=$(pidof webui 2>/dev/null); [ -n "$P" ] && kill $P 2>/dev/null
"$MODDIR/webui-daemon.sh" >/dev/null 2>&1 &
WEBP=8088
[ -f "$MODDIR/webui.conf" ] && . "$MODDIR/webui.conf" && WEBP=${WEBUI_PORT:-8088}
log "WebUI(Rust) 守护已启动，端口 $WEBP"

# 保持唤醒（防 Doze/休眠把进程掐掉；webui.conf 里 KEEP_AWAKE=0 可关）
pkill -f "$MODDIR/keepawake.sh" 2>/dev/null
"$MODDIR/keepawake.sh" daemon >> "$MODDIR/keepawake.log" 2>&1 &
log "保持唤醒守护已启动"

# 可选：本地端口转发（forward.txt → rinetd），默认没有规则
"$MODDIR/forward.sh" restart >/dev/null 2>&1

while true; do
  TOKEN=$(tr -d ' \t\r\n' < "$TOKEN_FILE" 2>/dev/null)

  if [ -z "$TOKEN" ]; then
    log "token.txt 为空，60 秒后重试。请把 Cloudflare 隧道 token 写进 $TOKEN_FILE"
    sleep 60
    continue
  fi

  rotate_log
  date +%s > "$START_TS" 2>/dev/null
  log "启动 cloudflared 隧道"
  "$BIN" tunnel --no-autoupdate run --token "$TOKEN" >> "$LOG" 2>&1
  log "cloudflared 退出（code $?），10 秒后重启"
  sleep 10
done
