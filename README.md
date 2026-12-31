# Clangd Profiles

[Winc](https://winc.si) 插件。同一套源码存在多个构建目标时，在状态栏切换 clangd 使用的 `compile_commands.json`，各配置的索引独立保存、互不覆盖。

## 功能

- 在状态栏切换构建配置
- 每个配置使用独立的 cache 目录，删除 build 目录不会丢失索引
- 支持本目录配置与全局配置，同名时本目录优先
- 标记缺少 `compile_commands.json` 的配置
- 切换时移除 clangd 不支持的 GCC 编译参数

## 安装

在 Winc 中打开“设置 → 插件 → 添加插件 → 从 Git 地址安装”，填写：

```
https://github.com/SdKay/winc-clangd-profiles
```

要求 Winc 0.4.0 及以上版本并启用官方 C & C++ 插件；项目所在主机为 Linux、macOS 或 WSL，已安装 clangd；不支持 Windows 本地目录。

## 使用

1. 打开任意 C/C++ 文件。
2. 点击状态栏的层叠图标打开配置页，添加配置的名称和 `compile_commands.json` 路径。
3. 点击状态栏的 `clangd: <名称>` 切换配置。
4. 点击状态栏的 clangd，执行“重新启动语言服务器”。

字段说明、全局配置、clangd 启动参数和插件读写的文件见[插件说明](plugins/clangd-profiles/README.md)。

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
4. 在 [winc-registry](https://github.com/DEEIX-AI/winc-registry) 中更新 `plugins/sdking.clangd-profiles.toml` 的版本号和提交号。

## 许可证

[MIT](LICENSE)

作者：sdking.xing <sdkxyx@gmail.com>
