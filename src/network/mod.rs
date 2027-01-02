#[cfg(any(test, not(windows)))]
pub mod mock;
#[cfg(windows)]
pub mod windows_net;

use crate::model::{ipv4, Address, Backup, NetConfig};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterType {
    Ethernet,
    WiFi,
    Usb,
    Virtual,
    Other,
}

impl AdapterType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ethernet => "以太网",
            Self::WiFi => "Wi-Fi",
            Self::Usb => "USB 网卡",
            Self::Virtual => "虚拟网卡",
            Self::Other => "网络适配器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkStatus {
    Up,
    Down,
    Disabled,
    Dormant,
    Unknown,
}

impl LinkStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Up => "已连接",
            Self::Down => "未连接",
            Self::Disabled => "已禁用",
            Self::Dormant => "休眠",
            Self::Unknown => "未知",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterInfo {
    pub guid: String,
    pub name: String,
    pub description: String,
    pub if_index: u32,
    pub adapter_type: AdapterType,
    pub status: LinkStatus,
    pub mac_address: String,
    pub link_speed_bps: u64,
    pub mtu: u32,
    pub dhcp_enabled: bool,
    pub dhcp_server: String,
    pub lease_obtained: Option<String>,
    pub lease_expires: Option<String>,
}

impl AdapterInfo {
    #[allow(dead_code)]
    pub fn connected(&self) -> bool {
        self.status == LinkStatus::Up
    }

    pub fn display_label(&self) -> String {
        format!("{} · {}", self.name, self.description)
    }

    pub fn format_speed(&self) -> String {
        let bps = self.link_speed_bps;
        if bps == 0 || bps == u64::MAX {
            return "—".to_string();
        }
        if bps >= 1_000_000_000 {
            let gbps = bps as f64 / 1_000_000_000.0;
            if (gbps.fract()).abs() < 0.05 {
                format!("{:.0} Gbps", gbps)
            } else {
                format!("{:.1} Gbps", gbps)
            }
        } else if bps >= 1_000_000 {
            format!("{} Mbps", bps / 1_000_000)
        } else if bps >= 1_000 {
            format!("{} Kbps", bps / 1_000)
        } else {
            format!("{bps} bps")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdapterSnapshot {
    pub adapter: Option<AdapterInfo>,
    pub settings: NetConfig,
    pub warning: String,
    pub live_ipv4: Vec<Address>,
    pub live_ipv6: Vec<String>,
    pub live_gateways: Vec<String>,
    pub live_dns: Vec<String>,
    pub connected: bool,
    pub duplicate: bool,
    pub pending_address: bool,
}

impl AdapterSnapshot {
    pub fn check(&mut self, dns_only: bool) -> Result<(), String> {
        if !dns_only && !self.warning.is_empty() {
            return Err(self.warning.clone());
        }
        self.settings.validate(dns_only)
    }

    pub fn display_ipv4_list(&self) -> Vec<String> {
        if self.settings.dhcp {
            self.live_ipv4.iter().map(Address::cidr).collect()
        } else if !self.settings.addresses.is_empty() {
            self.settings.addresses.iter().map(Address::cidr).collect()
        } else {
            self.live_ipv4.iter().map(Address::cidr).collect()
        }
    }

    pub fn format_summary(&self) -> String {
        let mut lines = Vec::new();
        if let Some(info) = &self.adapter {
            lines.push(format!("网卡名称: {}", info.name));
            lines.push(format!("设备型号: {}", info.description));
            lines.push(format!(
                "连接状态: {} ({})",
                info.status.label(),
                info.adapter_type.label()
            ));
            lines.push(format!("MAC 地址: {}", info.mac_address));
            lines.push(format!("链路速率: {}", info.format_speed()));
            lines.push(format!("MTU: {}", info.mtu));
            lines.push(format!("接口索引: {} | GUID: {}", info.if_index, info.guid));
            lines.push(format!(
                "DHCP: {}",
                if self.settings.dhcp { "已启用" } else { "静态配置" }
            ));
            if !info.dhcp_server.is_empty() {
                lines.push(format!("DHCP 服务器: {}", info.dhcp_server));
            }
            if let Some(exp) = &info.lease_expires {
                lines.push(format!("租约到期: {}", exp));
            }
        }
        let v4: Vec<String> = self.live_ipv4.iter().map(Address::cidr).collect();
        lines.push(format!(
            "IPv4 地址: {}",
            if v4.is_empty() {
                "无".to_string()
            } else {
                v4.join(", ")
            }
        ));
        if !self.live_ipv6.is_empty() {
            lines.push(format!("IPv6 地址: {}", self.live_ipv6.join(", ")));
        }
        lines.push(format!(
            "默认网关: {}",
            if self.live_gateways.is_empty() {
                if self.settings.gateway.is_empty() {
                    "无".to_string()
                } else {
                    self.settings.gateway.clone()
                }
            } else {
                self.live_gateways.join(", ")
            }
        ));
        let dns = if !self.live_dns.is_empty() {
            self.live_dns.join(", ")
        } else if !self.settings.dns.is_empty() {
            self.settings.dns.join(", ")
        } else {
            "自动获取".to_string()
        };
        lines.push(format!("DNS 服务器: {}", dns));
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpEntry {
    pub if_index: u32,
    pub adapter_name: String,
    pub ip: String,
    pub mac: String,
    pub entry_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingHop {
    pub seq: u32,
    pub success: bool,
    pub rtt_ms: Option<u32>,
    pub ttl: Option<u8>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingSummary {
    pub target: String,
    pub sent: u32,
    pub received: u32,
    pub min_ms: Option<u32>,
    pub avg_ms: Option<u32>,
    pub max_ms: Option<u32>,
    pub hops: Vec<PingHop>,
}

impl PingSummary {
    pub fn loss_percent(&self) -> u32 {
        if self.sent == 0 {
            return 0;
        }
        ((self.sent - self.received) * 100) / self.sent
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanHost {
    pub ip: String,
    pub rtt_ms: Option<u32>,
    pub mac: String,
    pub is_self: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanResult {
    pub subnet: String,
    pub duration_ms: u64,
    pub hosts: Vec<ScanHost>,
}

/// Lightweight OUI prefix lookup for common industrial automation & PC vendors.
pub fn lookup_mac_vendor(mac: &str) -> &'static str {
    let clean: String = mac
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .take(6)
        .collect();
    if clean.len() < 6 {
        return "";
    }
    match clean.as_str() {
        "001B1B" | "000E8C" | "286336" => "Siemens",
        "BCAD28" | "C056E3" | "4419B6" => "Hikvision",
        "3CEF8C" | "A0BD1D" => "Dahua",
        "00000A" => "Omron",
        "00180B" => "Mitsubishi",
        "003053" => "Basler",
        "0000BC" => "Rockwell",
        "000105" => "Beckhoff",
        "A8A159" | "E884A5" | "3C58C2" => "Intel",
        "00E04C" => "Realtek",
        "50C7BF" => "TP-Link",
        "00E0FC" => "Huawei",
        "001AA1" => "Cisco",
        _ => "",
    }
}

pub trait NetworkBackend: Send + Sync {
    fn list_adapters(&self) -> Result<Vec<AdapterInfo>, String>;
    fn read_snapshot(&self, adapter: &AdapterInfo) -> Result<AdapterSnapshot, String>;
    fn run_netsh(&self, adapter: &AdapterInfo, operation: &str, args: &str) -> Result<(), String>;
    fn set_adapter_enabled(&self, adapter: &AdapterInfo, enabled: bool) -> Result<(), String>;
    fn dhcp_release(&self, adapter: &AdapterInfo) -> Result<String, String>;
    fn dhcp_renew(&self, adapter: &AdapterInfo) -> Result<String, String>;
    fn flush_dns(&self) -> Result<String, String>;
    fn read_arp_table(&self, adapters: &[AdapterInfo]) -> Result<Vec<ArpEntry>, String>;
    fn ping(&self, target: &str, count: u32, timeout_ms: u32) -> Result<PingSummary, String>;
    fn scan_subnet_24(
        &self,
        subnet_input: &str,
        adapters: &[AdapterInfo],
        self_ips: &[String],
        gateways: &[String],
    ) -> Result<ScanResult, String>;
}

pub fn create_default_backend() -> Box<dyn NetworkBackend> {
    #[cfg(windows)]
    {
        Box::new(windows_net::WindowsNetworkBackend)
    }
    #[cfg(not(windows))]
    {
        Box::new(mock::MockNetworkBackend::with_demo_data())
    }
}

fn write_ip(
    backend: &dyn NetworkBackend,
    adapter: &AdapterInfo,
    config: &NetConfig,
) -> Result<(), String> {
    if config.dhcp {
        return backend.run_netsh(adapter, "set address", "source=dhcp");
    }
    let gw = if config.gateway.is_empty() {
        0
    } else {
        ipv4::parse_usable(&config.gateway, "网关")?
    };

    let mut ordered = config.addresses.clone();
    ordered.sort_by_key(|row| {
        let matches_gw = if gw != 0 {
            let ip = ipv4::parse_number(&row.ip, "IP").unwrap_or(0);
            let mask = ipv4::parse_number(&row.mask, "掩码").unwrap_or(0);
            ipv4::same_subnet(ip, gw, mask)
        } else {
            false
        };
        if matches_gw { 0 } else { 1 }
    });

    for (idx, row) in ordered.iter().enumerate() {
        let args = format!("address={} mask={}", row.ip, row.mask);
        if idx == 0 {
            let gw_arg = if config.gateway.is_empty() {
                "none"
            } else {
                &config.gateway
            };
            backend.run_netsh(
                adapter,
                "set address",
                &format!("source=static {args} gateway={gw_arg}"),
            )?;
        } else {
            backend.run_netsh(adapter, "add address", &args)?;
        }
    }
    Ok(())
}

fn write_dns(
    backend: &dyn NetworkBackend,
    adapter: &AdapterInfo,
    config: &NetConfig,
) -> Result<(), String> {
    if config.dns.is_empty() {
        return backend.run_netsh(adapter, "set dnsservers", "source=dhcp");
    }
    backend.run_netsh(
        adapter,
        "set dnsservers",
        &format!("source=static address={} validate=no", config.dns[0]),
    )?;
    for (idx, server) in config.dns.iter().enumerate().skip(1) {
        backend.run_netsh(
            adapter,
            "add dnsservers",
            &format!("address={} index={} validate=no", server, idx + 1),
        )?;
    }
    Ok(())
}

fn verify_state(
    backend: &dyn NetworkBackend,
    adapter: &AdapterInfo,
    expected: &NetConfig,
    check_ip: bool,
    check_dns: bool,
    poll_delay_ms: u64,
) -> Result<(), String> {
    for attempt in 0..16 {
        if attempt > 0 && poll_delay_ms > 0 {
            thread::sleep(Duration::from_millis(poll_delay_ms));
        }
        let state = backend.read_snapshot(adapter)?;
        if check_dns && state.settings.dns != expected.dns {
            continue;
        }
        if check_ip && !expected.same_ip(&state.settings) {
            continue;
        }
        if check_ip && !expected.dhcp && state.connected {
            if state.duplicate {
                return Err("Windows 检测到 IP 地址冲突。".to_string());
            }
            let live_set: Vec<&str> = state.live_ipv4.iter().map(|a| a.ip.as_str()).collect();
            if state.pending_address
                || expected
                    .addresses
                    .iter()
                    .any(|a| !live_set.contains(&a.ip.as_str()))
            {
                continue;
            }
        }
        return Ok(());
    }
    Err("回读的网络设置与目标配置不一致。".to_string())
}

pub fn is_append(before: &NetConfig, target: &NetConfig) -> bool {
    !before.dhcp
        && before.gateway == target.gateway
        && target.addresses.len() == before.addresses.len() + 1
        && before
            .addresses
            .iter()
            .zip(target.addresses.iter())
            .all(|(a, b)| a.cidr() == b.cidr())
}

/// Applies a network configuration with pre-write backup, read-back verification (including DAD conflict check),
/// and automatic rollback on failure.
pub fn apply_config<F>(
    backend: &dyn NetworkBackend,
    adapter: &AdapterInfo,
    mut before: NetConfig,
    mut target: NetConfig,
    dns_only: bool,
    poll_delay_ms: u64,
    mut save_backup: F,
) -> Result<bool, String>
where
    F: FnMut(Backup) -> Result<(), String>,
{
    before.validate(dns_only)?;
    target.validate(dns_only)?;

    let mut current = backend.read_snapshot(adapter)?;
    current.check(dns_only)?;

    if (!dns_only && !current.settings.same_ip(&before)) || current.settings.dns != before.dns {
        return Err("确认期间网卡配置已变化，请刷新后重试。".to_string());
    }

    let change_ip = !dns_only && !before.same_ip(&target);
    let change_dns = before.dns != target.dns;
    if !change_ip && !change_dns {
        return Ok(false);
    }

    save_backup(Backup {
        previous: before.clone(),
        dns_only: !change_ip,
    })?;

    let apply_result = (|| -> Result<(), String> {
        if change_ip {
            if is_append(&before, &target) {
                if let Some(last) = target.addresses.last() {
                    backend.run_netsh(
                        adapter,
                        "add address",
                        &format!("address={} mask={}", last.ip, last.mask),
                    )?;
                }
            } else {
                write_ip(backend, adapter, &target)?;
            }
        }
        if change_dns {
            write_dns(backend, adapter, &target)?;
        }
        verify_state(backend, adapter, &target, change_ip, true, poll_delay_ms)?;
        Ok(())
    })();

    match apply_result {
        Ok(()) => Ok(true),
        Err(failure) => {
            let mut rollback_errors = Vec::new();
            if change_ip {
                if let Err(e) = write_ip(backend, adapter, &before) {
                    rollback_errors.push(e);
                }
            }
            match backend.read_snapshot(adapter) {
                Ok(snap) => {
                    if snap.settings.dns != before.dns {
                        if let Err(e) = write_dns(backend, adapter, &before) {
                            rollback_errors.push(e);
                        }
                    }
                }
                Err(e) => rollback_errors.push(e),
            }
            if let Err(e) =
                verify_state(backend, adapter, &before, change_ip, true, poll_delay_ms)
            {
                rollback_errors.push(e);
            }

            let suffix = if rollback_errors.is_empty() {
                "已自动恢复原配置。".to_string()
            } else {
                format!(
                    "恢复遇到问题，请检查网卡并使用「恢复上次」。\n{}",
                    rollback_errors.join("\n")
                )
            };
            Err(format!("应用失败：{failure}\n{suffix}"))
        }
    }
}
