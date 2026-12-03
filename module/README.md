# Cloudflare Tunnel for Magisk

把手机上的服务通过 Cloudflare Tunnel 暴露到公网，不需要公网 IP，也不需要在路由器上开端口。

模块自带 aarch64 `cloudflared`，由 Magisk `service.sh` 开机拉起；另带一个 Rust 写的只读 WebUI（8088，仅局域网）。

## 安装

1. Zero Trust → Networks → Tunnels → 创建隧道 → 复制 token。
2. token 写进 `token.txt`（一行），与其他文件一起打 zip。
3. Magisk / KernelSU 刷入，重启。

## 配置入口

在隧道后台加 Public Hostname：

| 域名 | 服务 |
| --- | --- |
| `open.example.com` | `http://127.0.0.1:5244` |
| `api.example.com` | `http://127.0.0.1:3000` |

只监听回环的服务必须写 `127.0.0.1:端口`，写手机 LAN IP 会 502。

## WebUI（仅局域网）

`http://<手机IP>:8088`，四个页签：

- 概览：入口数 / 在线 / 离线，最近三条
- 规则：全部 ingress，显示状态码（2xx/3xx 绿、4xx 黄、5xx 红、端口通灰）
- 日志：`cloudflared.log` 尾部 120 行，3 秒刷新
- 关于：版本、端口、访问范围

接口：`/api/ingress`、`/api/log`、`/health`。只读，无写接口。

## 远程更新

`module.prop` 里的 `updateJson=` 指向一份 JSON，管理器会比对 `versionCode`：

```json
{"version":"2026.11.2-custom","versionCode":20261115,
 "zipUrl":"https://example.com/cloudflared-magisk.zip","changelog":""}
```

仓库根的 `release.sh` 负责打包并生成 update.json：

```sh
ZIP_URL=https://example.com/cloudflared-magisk.zip ./release.sh
```

zipUrl 必须直链；公开 Release 前先删掉 `token.txt`（安装脚本会保留设备上已有的 token）。

## 可选转发

`rinetd` + `forward.sh`，规则写在 `forward.txt`：`5744|192.168.1.50|8080`，执行 `forward.sh restart`。

## 日志

`cloudflared.log`（2MB 轮转，留 200KB）、`webui.log`；`pidof cloudflared` / `pidof webui`。
