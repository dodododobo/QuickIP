# QuickIP v2.0 · Rust 原生版

QuickIP 是一款面向 Windows 11 的纯原生 Rust 网络配置与现场诊断工具，单文件免安装、零 WebView 依赖。现场调试 PLC、工业相机、交换机和服务器时，可实时检视网卡全量状态、同网卡配置多静态 IPv4、一键切换命名方案、从系统托盘快速操作，并内置快速 Ping 与 ARP 邻居表排查连通性。

## 技术栈

- **GUI 框架**：`egui` / `eframe`（原生 GPU 渲染、支持 Per-Pixel 透明视口、自动加载 Windows 系统微软雅黑 / Segoe UI / Consolas 字体）。
- **Windows 原生集成**（`windows` crate 直接调用 Win32 API）：
  - **DWM 材质引擎**：`DwmSetWindowAttribute`（Windows 11 原生 Mica / Mica Alt / Acrylic / 深色标题栏 / 圆角）+ `SetWindowCompositionAttribute`（高通透毛玻璃实时模糊与 Alpha 染色调节）+ 自绘液态玻璃高光边框与磨砂卡片层。
  - **网络底层**：Win32 IP Helper API（`GetAdaptersAddresses`、`GetIpNetTable`、`IcmpSendEcho`）高速读取全量网卡、ARP 邻居表与 ICMP 连通性，结合注册表与 `netsh` 完成静态多 IP、网关、DNS 写入、回读校验（含 DAD 冲突检测）与失败自动回滚。
  - **系统集成**：原生 `Shell_NotifyIconW` 动态状态托盘图标、单实例互斥锁（`CreateMutexW`）、UAC 管理员清单（`app.manifest`）、计划任务开机自启（`QuickIP-AutoStart`）。

## 外观与五种窗口材质

支持 **跟随系统 / 浅色 / 深色** 主题，并内置五种可实时切换的窗口材质：

1. **纯色（Solid）**：高对比度不透明背景。
2. **云母（Mica）**：Windows 11 原生云母材质。
3. **云母增强（Mica Alt）**：更深邃层次的增强云母材质。
4. **亚克力（Acrylic）**：Windows 原生亚克力模糊透视效果。
5. **液态玻璃（Liquid Glass）**：高通透实时毛玻璃 + 滑块实时调节 **窗口透明度 / 毛玻璃染色强度 / 液态玻璃高光边框 / 卡片磨砂质感**。

## 核心功能

### 1. 网卡信息与当前网络配置检视面板
- 实时展示连接状态、网卡类型（以太网 / Wi-Fi / USB / 虚拟网卡）、MAC 地址、链路速率（如 `1 Gbps`）、MTU、接口索引 / GUID、DHCP 开关与租约 / DHCP 服务器。
- 完整呈现当前生效的所有 IPv4（含掩码 / CIDR）、IPv6、默认网关、DNS 服务器，支持**一键复制任意项**或**复制整份配置摘要**。
- 快捷网卡控制：**启用/禁用网卡**、**释放/续约 DHCP**、**刷新 DNS 缓存**。

### 2. IPv4 与方案管理（兼容 QuickIP v1.1 数据）
- 同网卡多静态 IPv4（自动支持 `255.255.255.0` 与 `/24` 前缀校验，自动校验主机/网络/广播地址、重复 IP 与网关同网段合法性）。
- 独立修改 DNS（「仅应用 DNS」）与内置「自动获取 (DHCP)」方案。
- 命名方案增删改、**搜索过滤**、**JSON 导入/导出**。
- 修改前自动备份（`previous-<GUID>.json`）+ 回读校验（含 IP 冲突检测）+ 失败自动回滚 + **一键恢复上次**。
- 系统托盘常驻（蓝=静态 IP / 绿=DHCP / 橙=未连接 / 红=异常）+ 独立悬浮**快捷面板**（切网卡、一键切方案、追加/替换临时 IP、恢复上次）。

### 3. 轻量现场诊断
- **快速 Ping 测试**：一键测网关 / DNS / `223.5.5.5` / 自定义设备 IP，异步展示逐跳 RTT、TTL 与丢包统计。
- **ARP 邻居表**：实时读取当前网卡或全局 ARP 缓存，支持搜索过滤、一键复制 IP/MAC、一键发起 Ping。

## 构建与测试

在 Windows 11 x64 上安装 Rust 工具链（MSVC 或 GNU）后，在项目根目录执行：

```powershell
.\build.ps1
```

生成的单文件可执行程序为 `.\QuickIP.exe`（已通过 `build.rs` 嵌入 `QuickIP.ico` 与 UAC 管理员清单 `app.manifest`）。

运行单元测试：

```powershell
.\build.ps1 -Test
# 或
cargo test
```

## 源码导航

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | 程序入口、单实例互斥锁、`--tray` 参数与透明视口启动 |
| `src/model/` | IPv4/掩码校验、`NetConfig`/`Backup` 模型、v1.1 兼容存储与导入导出、外观偏好 |
| `src/network/` | Win32 IP Helper / Registry / `netsh` / ICMP / ARP 后端、回读校验与自动回滚引擎、Mock 测试后端 |
| `src/platform/` | Win32 DWM 材质与液态玻璃引擎、`Shell_NotifyIconW` 动态托盘、系统主题与计划任务自启 |
| `src/ui/` | 玻璃质感主题与字体加载、网卡检视面板、方案编辑器、现场诊断面板、设置面板、托盘快捷面板 |
| `build.rs` · `app.manifest` · `QuickIP.ico` | Windows 资源与 UAC 管理员清单嵌入 |
