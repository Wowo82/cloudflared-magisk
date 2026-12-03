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

`module.prop` 里的 `updateJson=` 指向一份 JSON，管理器会比对 `versionCode`，有新版就在模块页亮更新按钮。

**主备两个源**（同一份内容，二选一挂载）：

| 源 | 地址 |
| --- | --- |
| 主（默认） | `https://cdn.jsdelivr.net/gh/Wowo82/cloudflared-magisk@main/update.json` |
| 备 | `https://raw.githubusercontent.com/Wowo82/cloudflared-magisk/main/update.json` |

主源挂了切备用：

```sh
su -c "sh /data/adb/modules/cloudflared_tunnel/update-source.sh github"
su -c "sh /data/adb/modules/cloudflared_tunnel/update-source.sh status"
```

说明：

- jsDelivr 国内一般可直连，但 `@main` 有缓存（最长 12 小时）；发版后可访问 `https://purge.jsdelivr.net/gh/Wowo82/cloudflared-magisk@main/update.json` 立即刷新
- GitHub raw 是权威源、无缓存，但国内经常连不上
- 两个地址返回同一份 update.json，`zipUrl` 都指向 GitHub Release 资产；如果 Release 下载也被墙，把 zip 放到自己的静态站再改 `zipUrl` 即可

## 可选转发

`rinetd` + `forward.sh`，规则写在 `forward.txt`：`5744|192.168.1.50|8080`，执行 `forward.sh restart`。

## 日志

`cloudflared.log`（2MB 轮转，留 200KB）、`webui.log`；`pidof cloudflared` / `pidof webui`。
