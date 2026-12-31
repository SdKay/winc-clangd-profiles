# winc-clangd-profiles

Winc 插件 [Clangd Profiles](plugins/clangd-profiles/README.md) 的源码仓库。

## 构建

```sh
cargo test
cargo build --release
```

本地调试时，将 `target/release/clangd-profiles`（Windows 为 `clangd-profiles.exe`）复制到 `plugins/clangd-profiles/.winc-bin/`，然后在 Winc 中通过“加载开发插件”选择 `plugins/clangd-profiles`。

## 发布

1. 同步修改 `plugin.json` 和 `Cargo.toml` 中的版本号并提交。
2. 推送标签 `v<版本号>`，GitHub Actions 构建各平台程序并创建 Release。
3. 执行 `python scripts/binaries.py v<版本号>`，将下载地址和校验值写入 `plugin.json` 后提交。
4. 在 [winc-registry](https://github.com/DEEIX-AI/winc-registry) 中将该提交登记到 `plugins/sdking.clangd-profiles.toml`。

## 许可证

[MIT](LICENSE)
