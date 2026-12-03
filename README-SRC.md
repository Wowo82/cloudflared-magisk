# cloudflared-tunnel 源码

Rust 只读 WebUI + Magisk 模块脚本。

```
rust-webui/            面板（std only，无第三方依赖）
  src/main.rs          内嵌 HTML（四页签）、解析 cloudflared.log 最后一条 ingress、
                       HTTP 状态码探测（http 发 GET /；https/tcp 只判端口）、/api/ingress、/api/log
  Cargo.toml           opt-level=z + lto + panic=abort + strip
  build.sh             交叉编译 aarch64-linux-android
module/                Magisk 脚本（不含 cloudflared / rinetd 二进制）
```

构建：

```sh
cd rust-webui
cargo build --release          # 本机跑
./build.sh                     # Android aarch64
```

本机调试：

```sh
CF_LOG=/path/to/cloudflared.log CF_PORT=8088 ./target/release/cf-webui
curl -s localhost:8088/api/ingress
```

打包（`module/` 里放入 cloudflared、rinetd、token.txt 后）：

```sh
cd module && zip -r9 ../cloudflared-magisk.zip .
```

`token.txt` 不要提交到公开仓库。
