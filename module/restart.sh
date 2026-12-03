#!/system/bin/sh
# 改完 token.txt 后执行：su -c "sh /data/adb/modules/cloudflared_tunnel/restart.sh"
pkill -f cloudflared 2>/dev/null || killall cloudflared 2>/dev/null
sleep 1
echo "已结束旧进程，service.sh 会在 10 秒内自动用新 token 重连"
echo "日志：tail -f /data/adb/modules/cloudflared_tunnel/cloudflared.log"
