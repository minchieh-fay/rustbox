# rustbox

基于 Rust `axum`、`tokio`、`serde` 和 `toml` 的 HTTP 程序执行服务。

## macOS 编译 arm64 Linux 静态程序

安装 Zig 和 `cargo-zigbuild` 后，在 macOS 上执行：

```bash
rustup target add aarch64-unknown-linux-musl --toolchain 1.97.1
cargo +1.97.1 zigbuild --release --target aarch64-unknown-linux-musl
```

生成的静态程序位于
`target/aarch64-unknown-linux-musl/release/rustbox`。当前 Zig 链接器与 Rust
1.100 的 AArch64 musl 链接参数不兼容，因此构建使用 Rust 1.97.1。

```bash
cargo run -- --port=8080 --bin=./bin
```

默认监听 `0.0.0.0:80`，配置文件为 `config.toml`，字段是 `port` 和 `bin`。
也支持环境变量 `RUSTBOX_PORT`、`RUSTBOX_BIN` 以及同名命令行参数覆盖配置。

`GET /api/` 是预留接口；`GET /api-run/<路径>` 和 `GET /api-bin/<路径>` 执行
bin 目录下的目标程序。重复的 `args` 参数用于传递多个参数，例如：

```text
/api-run/SaveUserNameAndOld.sh?args=%E5%BC%A0%E4%B8%89&args=33
```

`.sh` 使用 bash，`.ts`、`.js`、`.mjs` 使用 bun，`.py` 使用 python3，其他
文件直接执行。目标程序的工作目录设为其所在目录，因此脚本可以用相对路径
读取同目录文件和依赖。标准错误会附加到响应正文，非零退出码返回 HTTP 500。
