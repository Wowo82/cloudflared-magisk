#!/system/bin/sh
case "$0" in
  */*) MODDIR=${0%/*} ;;
  *)   MODDIR=$(pwd) ;;
esac
[ -x "$MODDIR/keepawake.sh" ] && "$MODDIR/keepawake.sh" off >/dev/null 2>&1
pkill -f "$MODDIR/keepawake.sh" 2>/dev/null
pkill -f cloudflared 2>/dev/null || killall cloudflared 2>/dev/null
pkill -f "$MODDIR/webui-daemon.sh" 2>/dev/null
P=$(pidof webui 2>/dev/null); [ -n "$P" ] && kill $P 2>/dev/null
pkill -f "busybox httpd" 2>/dev/null
P=$(pidof rinetd 2>/dev/null); [ -n "$P" ] && kill $P 2>/dev/null
rm -f "$MODDIR/cloudflared.log" "$MODDIR/keepawake.log" "$MODDIR/forward.log" "$MODDIR/start.ts" /data/local/tmp/cloudflared.log /data/local/tmp/webctl.req /data/local/tmp/webctl.fifo 2>/dev/null
