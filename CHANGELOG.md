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
