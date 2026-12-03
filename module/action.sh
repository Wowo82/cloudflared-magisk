#!/system/bin/sh
# Magisk 模块卡片上的「操作」按钮：点一下看运行状态
MODDIR=${0%/*}
LOG="$MODDIR/cloudflared.log"
PID=$(pidof cloudflared 2>/dev/null)

echo "===== 进程 ====="
if [ -n "$PID" ]; then
  echo "cloudflared 正在运行，PID: $PID"
else
  echo "cloudflared 没有运行"
fi

echo ""
echo "===== 公网入口面板 ====="
[ -f "$MODDIR/webui.conf" ] && . "$MODDIR/webui.conf"
echo "http://<手机局域网IP>:${WEBUI_PORT:-8088}"
if pidof webui >/dev/null 2>&1; then
  echo "webui(Rust) 正在运行"
else
  echo "webui 没有运行（看 webui.log）"
fi

echo ""
echo "===== 保持唤醒 ====="
"$MODDIR/keepawake.sh" status 2>/dev/null | sed 's/^/  /'

echo ""
echo "===== token ====="
TOKEN=$(tr -d ' \t\r\n' < /data/adb/modules/cloudflared_tunnel/token.txt 2>/dev/null)
if [ -z "$TOKEN" ]; then
  echo "token.txt 是空的，还没填 token"
else
  echo "已填写，长度 ${#TOKEN}，开头 ${TOKEN%"${TOKEN#???}"}..."
fi

echo ""
echo "===== 最近日志 ====="
if [ -f "$LOG" ]; then
  tail -n 20 "$LOG"
else
  echo "还没有日志文件"
fi
