#!/system/bin/sh
# Magisk 安装时执行
ui_print "- Cloudflare Tunnel for Magisk"
ui_print "- 设备架构: $ARCH"

case "$ARCH" in
  arm64) ;;
  *)
    abort "! 本模块只带 arm64 的 cloudflared，你的设备是 $ARCH，装不了"
    ;;
esac

# 升级安装时保留设备上已有的 token，不用包内的覆盖
if [ -s /data/adb/modules/cloudflared_tunnel/token.txt ]; then
  cp -f /data/adb/modules/cloudflared_tunnel/token.txt "$MODPATH/token.txt" 2>/dev/null
  ui_print "- 已保留设备上现有的 token"
fi

set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/cloudflared" 0 0 0755
set_perm "$MODPATH/rinetd" 0 0 0755
set_perm "$MODPATH/webui" 0 0 0755
set_perm "$MODPATH/service.sh" 0 0 0755
set_perm "$MODPATH/forward.sh" 0 0 0755
set_perm "$MODPATH/update-source.sh" 0 0 0755
set_perm "$MODPATH/keepawake.sh" 0 0 0755
set_perm "$MODPATH/webui-daemon.sh" 0 0 0755
set_perm "$MODPATH/restart.sh" 0 0 0755
set_perm "$MODPATH/uninstall.sh" 0 0 0755
set_perm "$MODPATH/action.sh" 0 0 0755
set_perm "$MODPATH/token.txt" 0 0 0644
set_perm "$MODPATH/forward.txt" 0 0 0644
set_perm "$MODPATH/webui.conf" 0 0 0644

ui_print "- 安装完成，内置 token 已就绪"
ui_print "- 重启后自动启动隧道 + 公网入口面板"
ui_print "- 面板: http://<手机局域网IP>:8088 （Rust 写的只读页）"
ui_print "- 日志: /data/adb/modules/cloudflared_tunnel/cloudflared.log"
