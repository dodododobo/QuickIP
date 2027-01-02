//! Native Windows network backend using Win32 IP Helper API, Registry, ICMP, and netsh.

use crate::model::{ipv4, Address, NetConfig};
use crate::network::{
    lookup_mac_vendor, AdapterInfo, AdapterSnapshot, AdapterType, ArpEntry, LinkStatus,
    NetworkBackend, PingHop, PingSummary, ScanHost, ScanResult,
};
use crate::platform::system::decode_oem_bytes;
use chrono::{DateTime, Local};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetAdaptersAddresses, GetIfTable2, GetIpNetTable, IcmpCloseHandle,
    IcmpCreateFile, IcmpSendEcho, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_INCLUDE_PREFIX,
    ICMP_ECHO_REPLY, IP_ADAPTER_ADDRESSES_LH, MIB_IF_TABLE2, MIB_IPNETTABLE,
    MIB_IPNET_TYPE_DYNAMIC, MIB_IPNET_TYPE_INVALID, MIB_IPNET_TYPE_OTHER, MIB_IPNET_TYPE_STATIC,
};
use windows::Win32::NetworkManagement::Ndis::{
    IfOperStatusDormant, IfOperStatusDown, IfOperStatusNotPresent, IfOperStatusUp,
    NET_IF_ADMIN_STATUS_DOWN,
};
use windows::Win32::Networking::WinSock::{
    IpDadStateDuplicate, IpDadStateInvalid, IpDadStateTentative, IpPrefixOriginManual, AF_INET,
    AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_MULTI_SZ, REG_SZ, REG_VALUE_TYPE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
const IF_TYPE_IEEE80211: u32 = 71;
const IF_TYPE_TUNNEL: u32 = 131;

pub struct WindowsNetworkBackend;

impl NetworkBackend for WindowsNetworkBackend {
    fn list_adapters(&self) -> Result<Vec<AdapterInfo>, String> {
        let mut adapters = Vec::new();
        for_each_adapter_raw(|aa| {
            if aa.IfType == IF_TYPE_SOFTWARE_LOOPBACK || aa.IfType == IF_TYPE_TUNNEL {
                return;
            }
            let if_index = unsafe { aa.Anonymous1.Anonymous.IfIndex };
            if if_index == 0 {
                return;
            }
            let guid = unsafe { cstr_to_string(aa.AdapterName.0) };
            if !guid.starts_with('{') || !guid.ends_with('}') {
                return;
            }
            let name = unsafe { pwstr_to_string(aa.FriendlyName) };
            let description = unsafe { pwstr_to_string(aa.Description) };
            let adapter_type = classify_adapter(aa.IfType, &description, &name);
            let status = map_oper_status(aa.OperStatus);
            let mac_address = format_mac(&aa.PhysicalAddress, aa.PhysicalAddressLength as usize);
            let link_speed_bps = aa.TransmitLinkSpeed.max(aa.ReceiveLinkSpeed);
            let mtu = aa.Mtu;
            let flags = unsafe { aa.Anonymous2.Flags };
            let dhcp_enabled = (flags & 0x0004) != 0; // IP_ADAPTER_DHCP_ENABLED
            let dhcp_server = unsafe { sockaddr_to_ipv4(aa.Dhcpv4Server.lpSockaddr) }
                .unwrap_or_default();

            let (lease_obtained, lease_expires) = read_lease_times(&guid);

            adapters.push(AdapterInfo {
                guid,
                name,
                description,
                if_index,
                adapter_type,
                status,
                mac_address,
                link_speed_bps,
                mtu,
                dhcp_enabled,
                dhcp_server,
                lease_obtained,
                lease_expires,
            });
        })?;

        // Merge administratively disabled adapters that GetAdaptersAddresses omits
        let seen_guids: HashSet<String> = adapters
            .iter()
            .map(|a| a.guid.to_ascii_uppercase())
            .collect();
        for disabled in list_disabled_adapters_via_if_table2() {
            if !seen_guids.contains(&disabled.guid.to_ascii_uppercase()) {
                adapters.push(disabled);
            }
        }

        adapters.sort_by(|a, b| {
            let rank = |s: LinkStatus| match s {
                LinkStatus::Up => 0u8,
                LinkStatus::Down | LinkStatus::Dormant => 1u8,
                LinkStatus::Disabled => 2u8,
                LinkStatus::Unknown => 3u8,
            };
            rank(a.status)
                .cmp(&rank(b.status))
                .then_with(|| a.if_index.cmp(&b.if_index))
        });
        Ok(adapters)
    }

    fn read_snapshot(&self, adapter: &AdapterInfo) -> Result<AdapterSnapshot, String> {
        let mut found: Option<AdapterSnapshot> = None;

        for_each_adapter_raw(|aa| {
            let guid = unsafe { cstr_to_string(aa.AdapterName.0) };
            if !guid.eq_ignore_ascii_case(&adapter.guid) {
                return;
            }
            let if_index = unsafe { aa.Anonymous1.Anonymous.IfIndex };
            let name = unsafe { pwstr_to_string(aa.FriendlyName) };
            let description = unsafe { pwstr_to_string(aa.Description) };
            let status = map_oper_status(aa.OperStatus);
            let connected = status == LinkStatus::Up;
            let flags = unsafe { aa.Anonymous2.Flags };
            let dhcp_enabled = (flags & 0x0004) != 0;
            let dhcp_server = unsafe { sockaddr_to_ipv4(aa.Dhcpv4Server.lpSockaddr) }
                .unwrap_or_default();
            let (lease_obtained, lease_expires) = read_lease_times(&guid);

            let info = AdapterInfo {
                guid: guid.clone(),
                name,
                description: description.clone(),
                if_index,
                adapter_type: classify_adapter(aa.IfType, &description, &adapter.name),
                status,
                mac_address: format_mac(&aa.PhysicalAddress, aa.PhysicalAddressLength as usize),
                link_speed_bps: aa.TransmitLinkSpeed.max(aa.ReceiveLinkSpeed),
                mtu: aa.Mtu,
                dhcp_enabled,
                dhcp_server,
                lease_obtained,
                lease_expires,
            };

            let mut live_ipv4 = Vec::new();
            let mut live_ipv6 = Vec::new();
            let mut duplicate = false;
            let mut pending_address = false;
            let mut manual_live_ips = Vec::new();

            let mut uni = aa.FirstUnicastAddress;
            while !uni.is_null() {
                let u = unsafe { &*uni };
                if let Some(ip4) = unsafe { sockaddr_to_ipv4(u.Address.lpSockaddr) } {
                    let mask = ipv4::mask_from_prefix(u.OnLinkPrefixLength)
                        .unwrap_or_else(|_| "255.255.255.0".to_string());
                    live_ipv4.push(Address::new(ip4.clone(), mask));
                    if u.DadState == IpDadStateDuplicate {
                        duplicate = true;
                    }
                    if u.DadState == IpDadStateTentative || u.DadState == IpDadStateInvalid {
                        pending_address = true;
                    }
                    if u.PrefixOrigin == IpPrefixOriginManual {
                        manual_live_ips.push(ip4);
                    }
                } else if let Some(ip6) = unsafe { sockaddr_to_ipv6(u.Address.lpSockaddr) } {
                    live_ipv6.push(format!("{ip6}/{}", u.OnLinkPrefixLength));
                }
                uni = u.Next;
            }

            let mut live_gateways = Vec::new();
            let mut gw = aa.FirstGatewayAddress;
            while !gw.is_null() {
                let g = unsafe { &*gw };
                if let Some(ip4) = unsafe { sockaddr_to_ipv4(g.Address.lpSockaddr) } {
                    live_gateways.push(ip4);
                }
                gw = g.Next;
            }

            let mut live_dns = Vec::new();
            let mut dns = aa.FirstDnsServerAddress;
            while !dns.is_null() {
                let d = unsafe { &*dns };
                if let Some(ip4) = unsafe { sockaddr_to_ipv4(d.Address.lpSockaddr) } {
                    live_dns.push(ip4);
                }
                dns = d.Next;
            }

            let mut snap = AdapterSnapshot {
                adapter: Some(info),
                settings: NetConfig::default(),
                warning: String::new(),
                live_ipv4,
                live_ipv6,
                live_gateways,
                live_dns,
                connected,
                duplicate,
                pending_address,
            };

            if let Ok((reg_cfg, reg_warn)) = read_registry_config(&guid, dhcp_enabled) {
                snap.settings = reg_cfg;
                snap.warning = reg_warn;
            } else {
                snap.settings.dhcp = dhcp_enabled;
                snap.warning = "无法从注册表读取完整 IPv4 设置。".to_string();
            }

            if snap.warning.is_empty()
                && manual_live_ips
                    .iter()
                    .any(|ip| !snap.settings.addresses.iter().any(|a| &a.ip == ip))
            {
                snap.warning = "检测到额外的临时 IPv4 地址，仅支持修改 DNS。".to_string();
            }

            found = Some(snap);
        })?;

        if let Some(snap) = found {
            if let Some(info) = &snap.adapter {
                if info.if_index != adapter.if_index && adapter.status != LinkStatus::Disabled {
                    return Err("网卡已移除或编号已变化，请刷新网卡列表。".to_string());
                }
            }
            return Ok(snap);
        }

        // Fallback for administratively disabled adapters: read from GetIfTable2 + Registry
        if let Some(disabled_info) = list_disabled_adapters_via_if_table2()
            .into_iter()
            .find(|a| a.guid.eq_ignore_ascii_case(&adapter.guid))
        {
            let mut snap = AdapterSnapshot {
                adapter: Some(disabled_info.clone()),
                settings: NetConfig::default(),
                warning: String::new(),
                live_ipv4: Vec::new(),
                live_ipv6: Vec::new(),
                live_gateways: Vec::new(),
                live_dns: Vec::new(),
                connected: false,
                duplicate: false,
                pending_address: false,
            };
            if let Ok((reg_cfg, reg_warn)) = read_registry_config(&disabled_info.guid, true) {
                snap.settings = reg_cfg;
                snap.warning = reg_warn;
            }
            return Ok(snap);
        }

        Err("网卡已移除或编号已变化，请刷新网卡列表。".to_string())
    }

    fn run_netsh(&self, adapter: &AdapterInfo, operation: &str, args: &str) -> Result<(), String> {
        let mut cmd_args: Vec<String> = vec!["interface".into(), "ipv4".into()];
        cmd_args.extend(operation.split_whitespace().map(String::from));
        cmd_args.push(format!("name={}", adapter.if_index));
        cmd_args.extend(args.split_whitespace().map(String::from));

        let output = Command::new("netsh.exe")
            .args(&cmd_args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("无法执行 netsh ({operation})：{e}"))?;

        if !output.status.success() {
            let stdout = decode_console_bytes(&output.stdout);
            let stderr = decode_console_bytes(&output.stderr);
            let msg = format!("{stdout} {stderr}").trim().to_string();
            return Err(format!(
                "{operation} ({}) {msg}",
                output.status.code().unwrap_or(-1)
            ));
        }
        Ok(())
    }

    fn set_adapter_enabled(&self, adapter: &AdapterInfo, enabled: bool) -> Result<(), String> {
        let state = if enabled { "enable" } else { "disable" };
        let safe_name = adapter.name.replace('"', "");
        let output = Command::new("netsh.exe")
            .raw_arg(format!(
                "interface set interface name=\"{safe_name}\" admin={state}"
            ))
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("切换网卡状态失败：{e}"))?;

        if !output.status.success() {
            let msg = format!(
                "{} {}",
                decode_console_bytes(&output.stdout),
                decode_console_bytes(&output.stderr)
            )
            .trim()
            .to_string();
            return Err(format!("切换网卡状态失败：{msg}"));
        }
        Ok(())
    }

    fn dhcp_release(&self, adapter: &AdapterInfo) -> Result<String, String> {
        run_ipconfig(&["/release", &adapter.name])
    }

    fn dhcp_renew(&self, adapter: &AdapterInfo) -> Result<String, String> {
        run_ipconfig(&["/renew", &adapter.name])
    }

    fn flush_dns(&self) -> Result<String, String> {
        run_ipconfig(&["/flushdns"])
    }

    fn read_arp_table(&self, adapters: &[AdapterInfo]) -> Result<Vec<ArpEntry>, String> {
        let mut size: u32 = 0;
        let ret = unsafe { GetIpNetTable(None, &mut size, true) };
        if ret == ERROR_NO_DATA.0 || size == 0 {
            return Ok(Vec::new());
        }
        if ret != ERROR_BUFFER_OVERFLOW.0 && ret != NO_ERROR.0 {
            return Err(format!("读取 ARP 表失败 (错误码 {ret})"));
        }

        let mut buffer = vec![0u8; size as usize];
        let table_ptr = buffer.as_mut_ptr() as *mut MIB_IPNETTABLE;
        let ret = unsafe { GetIpNetTable(Some(table_ptr), &mut size, true) };
        if ret == ERROR_NO_DATA.0 {
            return Ok(Vec::new());
        }
        if ret != NO_ERROR.0 {
            return Err(format!("读取 ARP 表失败 (错误码 {ret})"));
        }

        let mut entries = Vec::new();
        let count = unsafe { (*table_ptr).dwNumEntries as usize };
        let rows_ptr = unsafe { (*table_ptr).table.as_ptr() };
        for i in 0..count {
            let row = unsafe { &*rows_ptr.add(i) };
            let ip_bytes = row.dwAddr.to_ne_bytes();
            let ip = Ipv4Addr::from(ip_bytes).to_string();
            let mac = format_mac(&row.bPhysAddr, row.dwPhysAddrLen as usize);
            let entry_type = match unsafe { row.Anonymous.Type } {
                x if x == MIB_IPNET_TYPE_DYNAMIC => "动态",
                x if x == MIB_IPNET_TYPE_STATIC => "静态",
                x if x == MIB_IPNET_TYPE_INVALID => "无效",
                x if x == MIB_IPNET_TYPE_OTHER => "其他",
                _ => "未知",
            }
            .to_string();

            let adapter_name = adapters
                .iter()
                .find(|a| a.if_index == row.dwIndex)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| format!("接口 #{}", row.dwIndex));

            entries.push(ArpEntry {
                if_index: row.dwIndex,
                adapter_name,
                ip,
                mac,
                entry_type,
            });
        }
        Ok(entries)
    }

    fn ping(&self, target: &str, count: u32, timeout_ms: u32) -> Result<PingSummary, String> {
        let trimmed = target.trim();
        let ip: Ipv4Addr = trimmed
            .parse()
            .map_err(|_| format!("请输入有效的 IPv4 地址：{trimmed}"))?;
        let dest_addr = u32::from_ne_bytes(ip.octets());

        let handle = unsafe { IcmpCreateFile() }
            .map_err(|e| format!("无法初始化 ICMP 句柄：{e}"))?;

        let send_data = b"QuickIP-v2-Ping-Payload-32Bytes!";
        let reply_size = std::mem::size_of::<ICMP_ECHO_REPLY>() + send_data.len() + 64;
        let mut reply_buf = vec![0u8; reply_size];

        let mut hops = Vec::new();
        let mut received = 0u32;
        let mut rtts = Vec::new();

        for seq in 1..=count.max(1) {
            let ret = unsafe {
                IcmpSendEcho(
                    handle,
                    dest_addr,
                    send_data.as_ptr() as *const _,
                    send_data.len() as u16,
                    None,
                    reply_buf.as_mut_ptr() as *mut _,
                    reply_buf.len() as u32,
                    timeout_ms,
                )
            };

            if ret > 0 {
                let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
                if reply.Status == 0 {
                    received += 1;
                    rtts.push(reply.RoundTripTime);
                    hops.push(PingHop {
                        seq,
                        success: true,
                        rtt_ms: Some(reply.RoundTripTime),
                        ttl: Some(reply.Options.Ttl),
                        message: format!(
                            "来自 {} 的回复: 字节={} 时间={}ms TTL={}",
                            trimmed, reply.DataSize, reply.RoundTripTime, reply.Options.Ttl
                        ),
                    });
                } else {
                    hops.push(PingHop {
                        seq,
                        success: false,
                        rtt_ms: None,
                        ttl: None,
                        message: format!("请求失败 (ICMP 状态码 {})", reply.Status),
                    });
                }
            } else {
                hops.push(PingHop {
                    seq,
                    success: false,
                    rtt_ms: None,
                    ttl: None,
                    message: "请求超时。".to_string(),
                });
            }
        }

        let _ = unsafe { IcmpCloseHandle(handle) };

        let min_ms = rtts.iter().copied().min();
        let max_ms = rtts.iter().copied().max();
        let avg_ms = if rtts.is_empty() {
            None
        } else {
            Some(rtts.iter().sum::<u32>() / rtts.len() as u32)
        };

        Ok(PingSummary {
            target: trimmed.to_string(),
            sent: count.max(1),
            received,
            min_ms,
            avg_ms,
            max_ms,
            hops,
        })
    }

    fn scan_subnet_24(
        &self,
        subnet_input: &str,
        adapters: &[AdapterInfo],
        self_ips: &[String],
        gateways: &[String],
    ) -> Result<ScanResult, String> {
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::Mutex;

        let (base_u32, subnet_label) = ipv4::parse_cidr_24_base(subnet_input)?;
        let start = std::time::Instant::now();
        let self_set: HashSet<String> = self_ips.iter().cloned().collect();
        let gw_set: HashSet<String> = gateways.iter().cloned().collect();
        let cursor = AtomicU32::new(1);
        let found: Mutex<Vec<(u32, String, Option<u32>, bool)>> = Mutex::new(Vec::new());

        let worker_count = 32usize;
        std::thread::scope(|s| {
            for _ in 0..worker_count {
                s.spawn(|| {
                    // Each thread MUST own its own ICMP handle.
                    let handle = match unsafe { IcmpCreateFile() } {
                        Ok(h) => h,
                        Err(_) => return,
                    };
                    let send_data = b"QuickIP-Scan";
                    let reply_size =
                        std::mem::size_of::<ICMP_ECHO_REPLY>() + send_data.len() + 32;
                    let mut reply_buf = vec![0u8; reply_size];

                    loop {
                        let host = cursor.fetch_add(1, Ordering::Relaxed);
                        if host > 254 {
                            break;
                        }
                        let ip_u32 = base_u32 | host;
                        let ip_str = ipv4::format_u32(ip_u32);
                        if self_set.contains(&ip_str) {
                            if let Ok(mut list) = found.lock() {
                                list.push((ip_u32, ip_str, None, true));
                            }
                            continue;
                        }

                        let octets = ip_u32.to_be_bytes();
                        let dest_addr = u32::from_ne_bytes(octets);
                        let ret = unsafe {
                            IcmpSendEcho(
                                handle,
                                dest_addr,
                                send_data.as_ptr() as *const _,
                                send_data.len() as u16,
                                None,
                                reply_buf.as_mut_ptr() as *mut _,
                                reply_buf.len() as u32,
                                220,
                            )
                        };
                        if ret > 0 {
                            let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
                            if reply.Status == 0 {
                                if let Ok(mut list) = found.lock() {
                                    list.push((
                                        ip_u32,
                                        ip_str,
                                        Some(reply.RoundTripTime),
                                        false,
                                    ));
                                }
                            }
                        }
                    }

                    let _ = unsafe { IcmpCloseHandle(handle) };
                });
            }
        });

        let arp_map: HashMap<String, String> = self
            .read_arp_table(adapters)
            .unwrap_or_default()
            .into_iter()
            .map(|e| (e.ip, e.mac))
            .collect();

        let self_mac = adapters
            .first()
            .map(|a| a.mac_address.clone())
            .unwrap_or_else(|| "—".to_string());

        let mut rows = found.into_inner().unwrap_or_default();
        rows.sort_by_key(|(ip_u32, _, _, _)| *ip_u32);

        let hosts = rows
            .into_iter()
            .map(|(_, ip, rtt_ms, is_self)| {
                if is_self {
                    ScanHost {
                        ip,
                        rtt_ms: None,
                        mac: self_mac.clone(),
                        is_self: true,
                        note: "当前电脑".to_string(),
                    }
                } else {
                    let mac = arp_map
                        .get(&ip)
                        .cloned()
                        .unwrap_or_else(|| "—".to_string());
                    let vendor = lookup_mac_vendor(&mac);
                    let note = if gw_set.contains(&ip) {
                        if !vendor.is_empty() {
                            format!("默认网关 / {vendor}")
                        } else {
                            "默认网关".to_string()
                        }
                    } else {
                        vendor.to_string()
                    };
                    ScanHost {
                        ip,
                        rtt_ms,
                        mac,
                        is_self: false,
                        note,
                    }
                }
            })
            .collect();

        Ok(ScanResult {
            subnet: subnet_label,
            duration_ms: start.elapsed().as_millis() as u64,
            hosts,
        })
    }
}

fn for_each_adapter_raw<F>(mut visitor: F) -> Result<(), String>
where
    F: FnMut(&IP_ADAPTER_ADDRESSES_LH),
{
    let flags = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size: u32 = 32 * 1024;
    let mut buffer = vec![0u8; size as usize];

    for _ in 0..4 {
        let ptr = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let ret = unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(ptr), &mut size) };
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            buffer.resize(size as usize, 0);
            continue;
        }
        if ret != NO_ERROR.0 {
            return Err(format!("GetAdaptersAddresses 失败 (错误码 {ret})"));
        }
        let mut current = ptr;
        while !current.is_null() {
            let aa = unsafe { &*current };
            visitor(aa);
            current = aa.Next;
        }
        return Ok(());
    }
    Err("读取网卡列表缓冲区溢出。".to_string())
}

fn classify_adapter(if_type: u32, desc: &str, name: &str) -> AdapterType {
    let lower = format!("{} {}", desc, name).to_ascii_lowercase();
    if lower.contains("virtual")
        || lower.contains("hyper-v")
        || lower.contains("vmware")
        || lower.contains("vbox")
        || lower.contains("vethernet")
        || lower.contains("tap-")
        || lower.contains("wintun")
        || lower.contains("wireguard")
        || lower.contains("tailscale")
    {
        return AdapterType::Virtual;
    }
    if lower.contains("usb") || lower.contains("rndis") || lower.contains("asix") {
        return AdapterType::Usb;
    }
    match if_type {
        IF_TYPE_IEEE80211 => AdapterType::WiFi,
        IF_TYPE_ETHERNET_CSMACD => AdapterType::Ethernet,
        _ => AdapterType::Other,
    }
}

fn map_oper_status(status: windows::Win32::NetworkManagement::Ndis::IF_OPER_STATUS) -> LinkStatus {
    match status {
        x if x == IfOperStatusUp => LinkStatus::Up,
        x if x == IfOperStatusDown => LinkStatus::Down,
        x if x == IfOperStatusDormant => LinkStatus::Dormant,
        x if x == IfOperStatusNotPresent => LinkStatus::Disabled,
        _ => LinkStatus::Unknown,
    }
}

fn format_mac(bytes: &[u8], len: usize) -> String {
    let n = len.min(bytes.len());
    if n == 0 {
        return "—".to_string();
    }
    bytes[..n]
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join("-")
}

unsafe fn cstr_to_string(ptr: *const u8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(ptr as *const i8)
        .to_string_lossy()
        .into_owned()
}

unsafe fn pwstr_to_string(pwstr: PWSTR) -> String {
    if pwstr.0.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *pwstr.0.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(pwstr.0, len);
    OsString::from_wide(slice).to_string_lossy().into_owned()
}

unsafe fn sockaddr_to_ipv4(
    sockaddr: *const windows::Win32::Networking::WinSock::SOCKADDR,
) -> Option<String> {
    if sockaddr.is_null() {
        return None;
    }
    if (*sockaddr).sa_family != AF_INET {
        return None;
    }
    let sin = &*(sockaddr as *const SOCKADDR_IN);
    let octets = sin.sin_addr.S_un.S_addr.to_ne_bytes();
    Some(Ipv4Addr::from(octets).to_string())
}

unsafe fn sockaddr_to_ipv6(
    sockaddr: *const windows::Win32::Networking::WinSock::SOCKADDR,
) -> Option<String> {
    if sockaddr.is_null() {
        return None;
    }
    if (*sockaddr).sa_family != AF_INET6 {
        return None;
    }
    let sin6 = &*(sockaddr as *const SOCKADDR_IN6);
    let bytes = sin6.sin6_addr.u.Byte;
    Some(Ipv6Addr::from(bytes).to_string())
}

fn read_registry_config(guid: &str, fallback_dhcp: bool) -> Result<(NetConfig, String), String> {
    let subkey = format!(
        "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{guid}"
    );
    let hkey = open_hklm_read(&subkey)?;

    let dhcp = reg_read_dword(hkey, "EnableDHCP")
        .map(|v| v != 0)
        .unwrap_or(fallback_dhcp);
    let ips = reg_read_strings(hkey, "IPAddress");
    let masks = reg_read_strings(hkey, "SubnetMask");
    let gateways: Vec<String> = reg_read_strings(hkey, "DefaultGateway")
        .into_iter()
        .filter(|g| g != "0.0.0.0")
        .collect();
    let metrics = reg_read_strings(hkey, "DefaultGatewayMetric");
    let dns_raw = reg_read_strings(hkey, "NameServer").join(",");

    unsafe {
        let _ = RegCloseKey(hkey);
    }

    let mut cfg = NetConfig {
        name: String::new(),
        dhcp,
        addresses: Vec::new(),
        gateway: gateways.first().cloned().unwrap_or_default(),
        dns: dns_raw
            .split(|c| matches!(c, ',' | ' ' | ';' | '\t'))
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        ..Default::default()
    };

    for (i, ip) in ips.iter().enumerate() {
        if ip == "0.0.0.0" {
            continue;
        }
        let mask = masks
            .get(i)
            .ok_or_else(|| "网卡的地址与掩码数量不一致。".to_string())?;
        cfg.addresses.push(Address::new(ip.clone(), mask.clone()));
    }

    let mut warning = String::new();
    if gateways.len() > 1 || metrics.iter().any(|m| m != "0" && m != "1") {
        warning = "此网卡包含多个默认网关或自定义网关跃点数，仅支持修改 DNS。".to_string();
    }

    Ok((cfg, warning))
}

fn read_lease_times(guid: &str) -> (Option<String>, Option<String>) {
    let subkey = format!(
        "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{guid}"
    );
    let Ok(hkey) = open_hklm_read(&subkey) else {
        return (None, None);
    };
    let obtained = reg_read_dword(hkey, "LeaseObtainedTime").and_then(format_unix_ts);
    let expires = reg_read_dword(hkey, "LeaseTerminatesTime").and_then(format_unix_ts);
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    (obtained, expires)
}

fn format_unix_ts(secs: u32) -> Option<String> {
    if secs == 0 {
        return None;
    }
    DateTime::from_timestamp(secs as i64, 0)
        .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string())
}

fn open_hklm_read(subkey: &str) -> Result<HKEY, String> {
    let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status.is_err() {
        return Err(format!("无法打开注册表项 {subkey}"));
    }
    Ok(hkey)
}

fn reg_read_dword(hkey: HKEY, name: &str) -> Option<u32> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut val_type = REG_VALUE_TYPE::default();
    let mut data: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut val_type),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut len),
        )
    };
    if status.is_ok() && val_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

fn reg_read_strings(hkey: HKEY, name: &str) -> Vec<String> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut val_type = REG_VALUE_TYPE::default();
    let mut len: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut len),
        )
    };
    if status.is_err() || len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; len as usize];
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    };
    if status.is_err() {
        return Vec::new();
    }
    let u16s: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    if val_type == REG_MULTI_SZ {
        u16s.split(|&c| c == 0)
            .filter(|slice| !slice.is_empty())
            .map(|slice| {
                OsString::from_wide(slice)
                    .to_string_lossy()
                    .trim()
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .collect()
    } else if val_type == REG_SZ {
        let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
        let s = OsString::from_wide(&u16s[..end])
            .to_string_lossy()
            .trim()
            .to_string();
        if s.is_empty() { vec![] } else { vec![s] }
    } else {
        Vec::new()
    }
}

fn run_ipconfig(args: &[&str]) -> Result<String, String> {
    let output = Command::new("ipconfig.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("无法执行 ipconfig：{e}"))?;
    let stdout = decode_console_bytes(&output.stdout);
    let stderr = decode_console_bytes(&output.stderr);
    let combined = format!("{stdout} {stderr}").trim().to_string();
    if !output.status.success() {
        return Err(if combined.is_empty() {
            format!("ipconfig 执行失败 ({})", output.status.code().unwrap_or(-1))
        } else {
            combined
        });
    }
    Ok(if combined.is_empty() {
        "操作已完成。".to_string()
    } else {
        combined
    })
}

fn decode_console_bytes(bytes: &[u8]) -> String {
    decode_oem_bytes(bytes)
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn wide_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    OsString::from_wide(&slice[..end])
        .to_string_lossy()
        .trim()
        .to_string()
}

fn list_disabled_adapters_via_if_table2() -> Vec<AdapterInfo> {
    let mut result = Vec::new();
    let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    let status = unsafe { GetIfTable2(&mut table_ptr) };
    if status.is_err() || table_ptr.is_null() {
        return result;
    }

    unsafe {
        let count = (*table_ptr).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
        for row in rows {
            if row.AdminStatus != NET_IF_ADMIN_STATUS_DOWN {
                continue;
            }
            if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.Type == IF_TYPE_TUNNEL {
                continue;
            }
            // Bit 0 = HardwareInterface, Bit 1 = FilterInterface
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            let is_hardware = (flags & 0x01) != 0;
            let is_filter = (flags & 0x02) != 0;
            if is_filter || (!is_hardware && row.Type != IF_TYPE_ETHERNET_CSMACD && row.Type != IF_TYPE_IEEE80211) {
                continue;
            }
            let name = wide_slice_to_string(&row.Alias);
            if name.is_empty() {
                continue;
            }
            let description = wide_slice_to_string(&row.Description);
            let guid = format_guid(&row.InterfaceGuid);
            let mac_address = format_mac(&row.PhysicalAddress, row.PhysicalAddressLength as usize);
            let dhcp_enabled = read_registry_config(&guid, true)
                .map(|(c, _)| c.dhcp)
                .unwrap_or(true);

            result.push(AdapterInfo {
                guid,
                name: name.clone(),
                description: description.clone(),
                if_index: row.InterfaceIndex,
                adapter_type: classify_adapter(row.Type, &description, &name),
                status: LinkStatus::Disabled,
                mac_address,
                link_speed_bps: 0,
                mtu: row.Mtu,
                dhcp_enabled,
                dhcp_server: String::new(),
                lease_obtained: None,
                lease_expires: None,
            });
        }
        FreeMibTable(table_ptr as *const _);
    }
    result
}
