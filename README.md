# QuickIP v2.0 · Rust 原生版

QuickIP 是一款面向 Windows 11 的纯原生 Rust 网络配置工具，单文件免安装、零外部运行时依赖。现场调试 PLC、工业相机、交换机或服务器时，可以给同一张网卡配置多个静态 IPv4 地址、按设备或产线保存命名方案，并通过系统托盘快捷面板秒级切换。

## 技术栈与特性

- **原生 Rust + GPU 渲染 (`egui` / `eframe`)**：冷启动快、内存占用低，零 WebView / .NET 运行时依赖，单文件体积约 3.5 MB。
- **标准 Windows 11 WinUI 3 双栏界面**：
  - 保留原生系统标题栏，自动跟随 Windows 浅色 / 深色模式与系统强调色（`HKCU\...\DWM\AccentColor`）。
  - 统一加载 Windows 11 `Microsoft YaHei UI`（`msyh.ttc` index 1）作为中文/界面主字体、`Cascadia Mono` / `Consolas` 作为 IP/MAC 等宽字体。
- **原生 Win32 网络与系统集成**（`windows` crate）：
  - **网卡全量感知**：`GetAdaptersAddresses` + `GetIfTable2` 读取活动与已禁用网卡（禁用网卡后依然保留在列表中，可一键重新启用），`NotifyIpInterfaceChange` / `NotifyUnicastIpAddressChange` 监听网线插拔并实时刷新。
  - **可靠写入与回滚**：结合注册表与 `netsh` 完成同网卡多静态 IPv4（支持掩码与 `/24` 前缀校验）、默认网关、DNS 写入；修改前自动备份 + 16 次回读校验（含 Windows DAD IP 冲突检测）+ 失败自动回滚 + 一键恢复上次。
  - **中文控制台正确解码**：通过 `MultiByteToWideChar(CP_OEMCP)` 解码 `netsh` / `ipconfig` / `schtasks` 输出，避免简体中文 Windows 下报错乱码。
  - **系统托盘与快捷面板**：原生 `Shell_NotifyIconW` 动态状态图标（蓝=静态 IP / 绿=DHCP / 橙=未连接 / 红=异常），单击在托盘上方弹出快捷浮窗（失焦自动收起，支持切网卡、一键切方案、追加/替换临时 IP、恢复上次），双击打开主窗口；退出时若正在写入或回滚会自动等待完成再安全退出。
  - **方案效率与防误切保护**：支持方案关键词搜索（名称 / IP / 绑定网卡）、原生 Win32 文件对话框 JSON 导入导出（按名称合并）、从当前网卡一键载入配置与未保存状态提示；可选将方案绑定到指定网卡，误选其他网卡时顶部警示并强制二次确认。
  - **轻量现场诊断**：内置 WinUI 3 诊断弹窗，提供快速 Ping（网关 / DNS / 自定义目标）、ARP 邻居表（按当前网卡筛选、常见工控厂商 OUI 识别）与 `/24` 网段并发快扫（1–254 ICMP + ARP）。
  - **完整兼容 v1.1 数据**：自动读取 `%LOCALAPPDATA%\QuickIP`（及旧版 `FieldIP` 迁移）中的 `profiles.json`、`settings.json` 与 `previous-<GUID>.json`（网卡绑定字段可选，向后兼容）。

## 快捷网卡控制

主界面左侧「当前网卡详情」与顶部栏提供常用现场操作：
- **诊断**：打开现场诊断弹窗（快速 Ping / ARP 邻居表 / `/24` 网段快扫）。
- **一键复制摘要**：复制当前网卡名称、速率、MAC、IPv4/IPv6、网关与 DNS 摘要。
- **刷 DNS**：执行 `ipconfig /flushdns`。
- **释放 / 续约**：执行当前网卡的 DHCP `release` / `renew`。
- **启用 / 禁用**：一键启停当前目标网卡（支持包含空格的网卡名称）。

## 命令行静默切换（CLI）

适合现场批处理脚本、快捷方式或自动化工装一键切换网络：

```powershell
QuickIP.exe --list
QuickIP.exe --apply "产线 A"
QuickIP.exe --apply "产线 A" --adapter "以太网"
QuickIP.exe --apply "产线 A" --dns-only
QuickIP.exe --apply "DHCP"
```

退出码：`0` 成功 / 无变化，`1` 执行失败或参数错误，`2` 未找到方案，`3` 未找到目标网卡或绑定网卡不可用。

## 下载与构建

### 直接下载
- 正式版本：前往本仓库 **Releases** 页面直接下载 `QuickIP.exe` 与 `QuickIP.exe.sha256`。
- 最新构建：在 **Actions** 页面的构建产物（Artifacts）中下载 `QuickIP-v2.0-win64`。

### 本地从源码构建（Windows 11 x64）
安装 Rust 工具链（MSVC）后，在仓库根目录执行：

```powershell
.\build.ps1
```

构建完成后会在当前目录生成已嵌入应用图标和 UAC 管理员权限清单的 `QuickIP.exe`。

运行单元测试：

```powershell
.\build.ps1 -Test
# 或
cargo test
```

### 自动发布新版本
推送带 `v` 前缀的标签（例如 `git tag v2.0.0 && git push origin v2.0.0`），GitHub Actions 会自动运行测试、编译 Release 单文件 `QuickIP.exe` 并发布到 GitHub Releases。

## 源码导航

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | 程序入口、CLI 分发、单实例互斥锁、`--tray` 静默启动与窗口图标配置 |
| `src/cli.rs` | 命令行静默切换参数解析与无界面执行（`--apply` / `--adapter` / `--dns-only` / `--list` / `--help`） |
| `src/model/` | IPv4 / 掩码 / `/24` 网段解析校验、`NetConfig`（含可选网卡绑定）与 `Backup` 模型、v1.1 兼容存储、主题偏好 |
| `src/network/` | Win32 IP Helper (`GetAdaptersAddresses` / `GetIfTable2` / `GetIpNetTable` / `IcmpSendEcho`)、并发 `/24` 快扫与厂商识别、`netsh` 写入、回读校验与自动回滚引擎、Mock 测试后端 |
| `src/platform/` | Win32 标题栏深浅同步、原生文件对话框、控制台挂载、原生 `Shell_NotifyIconW` 托盘与单双击防抖、`NotifyIpInterfaceChange` 实时监听、OEM 控制台解码与计划任务自启 |
| `src/ui/` | WinUI 3 双栏主窗口、标准 Fluent 主题与字体配置、现场诊断弹窗（`diagnostics_modal.rs`）、系统托盘快捷浮窗（`quick_panel.rs`） |
| `build.rs` · `app.manifest` · `QuickIP.ico` | Windows 资源与 UAC 管理员清单嵌入 |
