## rust9 · 20261118

- WebUI 增加守护进程 `webui-daemon.sh`：异常退出或被系统清理后 5 秒自动拉起，日志 512KB 轮转
- 修复「手机放着不动，8088 面板先消失」的问题

## rust8 · 20261117

- 新增保持唤醒：持有内核 wakelock + 关闭 Doze，每 60 秒自检重取，避免息屏后全部入口 502
- `webui.conf` 新增 `KEEP_AWAKE` / `KEEP_SCREEN`，可用 `keepawake.sh on|off|status` 手动控制
- 面板概览新增「保持唤醒」状态行，模块操作按钮输出保持唤醒详情

# Changelog

## 2026.11.2-rust7 (20261116)

- 面板支持远程更新检查所需的 updateJson（Magisk / KernelSU 原生更新）
- 更新源主备：jsDelivr 为主、GitHub raw 为备，`update-source.sh` 一键切换
- 关于页显示当前更新源
- 发布脚本 release.sh：打包、算 sha256、生成 update.json，默认排除 token.txt

## 2026.11.2-rust6 (20261115)

- 探测改为 HTTP 状态码：2xx/3xx 绿、4xx 黄、5xx 红、端口通灰
- 多规则并行探测，结果缓存 3 秒

## 2026.11.2-rust5 (20261114)

- 四页签 App 风格界面：概览 / 规则 / 日志 / 关于
- 新增 /api/log（日志尾部 120 行，去 ANSI）

## 2026.11.2-rust4 (20261113)

- WebUI 首次改为卡片 + 底部导航形态
