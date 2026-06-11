# ssh-tunnel-cli

Rust SSH 隧道 CLI 工具 — 管理和批量启动 SSH 隧道（本地端口转发）。

## 技术栈

- **CLI**: clap 4 (derive)
- **异步运行时**: tokio
- **SSH**: russh 0.61 (纯 Rust SSH2 实现)
- **配置**: serde + toml
- **日志**: tracing

## 功能

- ✅ 多隧道配置管理
- ✅ 并发启动所有隧道
- ✅ 密码认证 & 密钥认证
- ✅ 自动重连（5 秒间隔）
- ✅ 配置校验

## 使用

```bash
# 校验配置
cargo run -- validate -c example/config.toml

# 列出隧道
cargo run -- list -c example/config.toml

# 启动所有隧道
cargo run -- start -c example/config.toml

# 设置日志级别
RUST_LOG=debug cargo run -- start -c config.toml
```

## 配置格式

见 `example/config.toml`。每个隧道需要指定 `ssh_password` 或 `ssh_key_path`。
