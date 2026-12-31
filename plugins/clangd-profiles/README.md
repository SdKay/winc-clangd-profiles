# Clangd Profiles

Winc 插件。按构建配置切换 clangd 使用的 `compile_commands.json`，各配置的索引独立保存。

## 环境要求

- Winc 0.4.0 及以上版本，并启用官方 C & C++ 插件
- 项目所在主机：Linux、macOS 或 WSL，已安装 clangd；不支持 Windows 本地目录

## 使用

配置页入口：

- 状态栏配置名旁的图标（打开 C/C++ 文件时显示）
- 标签栏的“clangd 构建配置”按钮
- 命令面板中的“clangd 构建配置”
- 状态栏下拉列表中的“管理配置…”（Winc 0.4.1 起可直接打开）

添加配置时填写以下字段，相对路径以当前打开的目录为基准。

| 字段 | 说明 |
| --- | --- |
| 名称 | 必填 |
| cache 目录 | 选填，默认 `.cache/<名称>` |
| json 路径 | 必填，`compile_commands.json` 的路径，可通过扫描选择 |

打开 C/C++ 文件后，点击状态栏的 `clangd: <名称>` 切换配置，然后执行“重新启动语言服务器”。Winc 未向插件开放重启语言服务器的接口。

下拉列表中以 `!` 标记的配置缺少 `compile_commands.json`。

## 全局配置

在配置页将配置保存到全局，并在目标目录勾选“继承全局配置”。同名配置以本目录为准。

## clangd 参数

- 启动参数不得包含 `--compile-commands-dir`，否则切换不生效。
- 交叉编译工具链需通过 `--query-driver` 指定编译器，设置位置为“设置 → 语言服务器 → C/C++ → 自定义命令”：

  ```
  clangd --background-index --query-driver=/opt/toolchain/**/arm-none-eabi-*
  ```

- 插件设置“clangd 忽略的编译参数”用于移除 clangd 不支持的 GCC 参数。

## 数据与权限

插件通过 Winc 在项目所在主机执行 `sh` 脚本，读写以下内容。插件不访问网络，不向其他服务发送数据。

| 路径 | 内容 |
| --- | --- |
| `.winc/clangd-profiles.json` | 本目录配置 |
| `~/.config/clangd-profiles/profiles.json` | 全局配置 |
| `.clangd` | 由插件维护的标记段 |
| `<cache 目录>` | `compile_commands.json` 软链接和 clangd 索引 |

插件另会查找当前目录下的 `compile_commands.json`（深度 5 层），并检查配置中的文件是否存在。

## 作者

sdking.xing <sdkxyx@gmail.com>
