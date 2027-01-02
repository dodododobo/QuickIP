# QuickIP v2.2 · Rust 原生 WinUI 3 版

QuickIP 是一款面向 Windows 11 的纯原生 Rust 网络配置工具，单文件免安装、零外部运行时依赖。现场调试 PLC、工业相机、交换机或服务器时，可以给同一张网卡配置多个静态 IPv4 地址、按设备或产线保存命名方案，并通过系统托盘快捷面板或 CLI 命令秒级切换。

## 技术栈与特性

- **原生 Rust + GPU 渲染 (`egui` / `eframe`)**：冷启动快、内存占用低，零 WebView / .NET 运行时依赖，单文件体积约 3.8 MB；全新设计透明无底板「极简双羽快切」Fluent 图标（同步覆盖 7 档分辨率 `QuickIP.ico`、窗口标题栏徽标与 4 状态动态托盘图标）。
- **微软官方 WinUI 3 架构（NavigationView + MVVM）与 5 档 Windows 11 DWM 材质引擎**：
  - 支持 **实色（Solid）**、**云母（Mica，Win11 默认）**、**云母增强（Mica Alt）**、**亚克力（Acrylic）**、**液态玻璃（Liquid Glass）** 五档原生材质；底层正确释放 `winit` 遗留模糊句柄并调用 `DwmExtendFrameIntoClientArea(-1)` + `DWMWA_SYSTEMBACKDROP_TYPE` + 实时 `DwmGetWindowAttribute` 回读校验，系统 Build 低于 Win11 22H2 或关闭系统透明效果时自动安全退回高对比度实色。
  - **亚克力 / 液态玻璃专属微调**：支持滑块实时调节玻璃通透度（15%–90%）与 1px 顶部高光折射边线，系统托盘快捷浮窗同步启用 Windows 11 圆角 Popup 亚克力。
  - 采用 Windows 11 设置 / PowerToys 标志性的 **可折叠左侧 `NavigationView`** + **左上角圆角内容画布（`NavigationViewContentGrid`）**，自动跟随系统浅色/深色与强调色（`HKCU\...\DWM\AccentColor`）。
  - 4 个独立页面告别弹窗堆砌：**方案配置**、**网卡概览**、**现场诊断**、底部固定 **设置**；内建完整 WinUI 3 控件库（`SettingsCard`、`SettingsExpander`、`ToggleSwitch`、`InfoBar`、`ContentDialog`、`CommandBar`、纯矢量 16px Fluent 图标）。
  - 统一加载 Windows 11 `Microsoft YaHei UI`（`msyh.ttc` index 1）作为界面主字体、`Cascadia Mono` / `Consolas` 作为 IP/MAC 等宽字体。
- **原生 Win32 网络与系统集成**（`windows` crate）：
  - **网卡全量感知**：`GetAdaptersAddresses` + `GetIfTable2` 读取活动与已禁用网卡（禁用网卡后依然保留在列表中，可一键重新启用），`NotifyIpInterfaceChange` / `NotifyUnicastIpAddressChange` 监听网线插拔并实时刷新。
  - **可靠写入与回滚**：结合注册表与 `netsh` 完成同网卡多静态 IPv4（支持掩码与 `/24` 前缀校验）、默认网关、DNS 写入；修改前自动备份 + 16 次回读校验（含 Windows DAD IP 冲突检测）+ 失败自动回滚 + 一键恢复上次。
  - **中文控制台正确解码**：通过 `MultiByteToWideChar(CP_OEMCP)` 解码 `netsh` / `ipconfig` / `schtasks` 输出，避免简体中文 Windows 下报错乱码。
  - **系统托盘与快捷面板**：原生 `Shell_NotifyIconW` 极简双羽动态状态图标（蓝=静态 IP / 绿=DHCP / 橙=未连接 / 红=异常），单击在托盘上方弹出 Win11 Popup 亚克力快捷浮窗（失焦自动收起，支持切网卡、一键切方案、追加/替换临时 IP、恢复上次），双击打开主窗口；退出时若正在写入或回滚会自动等待完成再安全退出。
  - **方案效率与防误切保护**：支持方案关键词搜索（名称 / IP / DNS / 绑定网卡）、原生 Win32 文件对话框 JSON 导入导出（按名称合并）、从当前网卡一键载入配置与未保存状态提示；可选将方案绑定到指定网卡，误选其他网卡时通过 `InfoBar` 顶部警示并强制 `ContentDialog` 二次确认。
  - **独立现场诊断页**：内置全页现场诊断，提供快速 Ping（网关 / DNS / 自定义目标）、ARP 邻居表（`ToggleSwitch` 筛选当前网卡、常见工控厂商 OUI 识别）与 `/24` 网段并发快扫（1–254 ICMP + ARP）。
  - **完整兼容 v1.1 / v2.1 数据**：自动读取 `%LOCALAPPDATA%\QuickIP`（及旧版 `FieldIP` 迁移）中的 `profiles.json`、`settings.json` 与 `previous-<GUID>.json`（新增材质与网卡绑定字段均向后兼容）。

## 页面导航一览

- **方案配置**：左侧方案搜索与列表 + 右侧 `SettingsExpander`（IPv4/网关、DNS）与绑定网卡卡片，底部固定应用与恢复上次栏。
- **网卡概览**：全宽检视网卡链路速率、MAC、MTU、IPv4/IPv6、网关、DNS、DHCP 租约与 GUID，点击 IP 即可复制；下方通过 `ToggleSwitch` 启停网卡、释放/续约 DHCP、刷新 DNS 缓存。
- **现场诊断**：Pivot 三标签页（快速 Ping / ARP 邻居表 / `/24` 网段快扫）。
- **设置**：应用主题、5 档 Windows 11 DWM 窗口材质（含通透度/高光调节与实时 DWM 诊断）、开机自启 / 确认 / 通知 / 记忆网卡 4 个 `ToggleSwitch`、可折叠 CLI 静默命令示例与配置目录复制。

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
- 最新构建：在 **Actions** 页面的构建产物（Artifacts）中下载 `QuickIP-win64`。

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
推送带 `v` 前缀的标签（例如 `git tag v2.1.0 && git push origin v2.1.0`），GitHub Actions 会自动运行测试、编译 Release 单文件 `QuickIP.exe` 并发布到 GitHub Releases。

## 源码导航

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | 程序入口、CLI 分发、单实例互斥锁、`--tray` 静默启动与窗口图标配置 |
| `src/cli.rs` | 命令行静默切换参数解析与无界面执行（`--apply` / `--adapter` / `--dns-only` / `--list` / `--help`） |
| `src/model/` | IPv4 / 掩码 / `/24` 网段解析校验、`NetConfig`（含可选网卡绑定）与 `Backup` 模型、v1.1 兼容存储、主题偏好 |
| `src/network/` | Win32 IP Helper (`GetAdaptersAddresses` / `GetIfTable2` / `GetIpNetTable` / `IcmpSendEcho`)、并发 `/24` 快扫与厂商识别、`netsh` 写入、回读校验与自动回滚引擎、Mock 测试后端 |
| `src/platform/` | Win32 标题栏深浅与颜色同步、原生文件对话框、控制台挂载、原生 `Shell_NotifyIconW` 托盘与单双击防抖、`NotifyIpInterfaceChange` 实时监听、OEM 控制台解码与计划任务自启 |
| `src/ui/tokens.rs` | 微软 WinUI 3 / Fluent 2 官方中性灰阶与强调色 Token、字体加载与图标生成 |
| `src/ui/controls/` | 独立 WinUI 3 控件库（`NavigationView`、`SettingsCard`、`SettingsExpander`、`ToggleSwitch`、`InfoBar`、`ContentDialog`、`CommandBar`、Fluent 矢量图标） |
| `src/ui/view_model.rs` | MVVM ViewModel 层（状态管理、后台工作线程与托盘事件调度） |
| `src/ui/pages/` | 4 个独立页面视图（`profiles.rs`、`adapter.rs`、`diagnostics.rs`、`settings.rs`） |
| `src/ui/quick_panel.rs` | 系统托盘 WinUI 3 快捷浮窗（Flyout） |
| `build.rs` · `app.manifest` · `QuickIP.ico` | Windows 资源与 UAC 管理员清单嵌入 |
