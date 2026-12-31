//! Mock network backend for cross-platform unit testing and non-Windows UI preview.

use crate::model::{Address, NetConfig};
use crate::network::{
    AdapterInfo, AdapterSnapshot, AdapterType, ArpEntry, LinkStatus, NetworkBackend, PingHop,
    PingSummary,
};
use std::collections::HashMap;
use std::sync::Mutex;

pub struct MockNetworkBackend {
    adapters: Mutex<Vec<AdapterInfo>>,
    snapshots: Mutex<HashMap<String, AdapterSnapshot>>,
    pub fail_next_op: Mutex<Option<String>>,
    pub simulate_duplicate: Mutex<bool>,
}

impl MockNetworkBackend {
    pub fn with_demo_data() -> Self {
        let eth = AdapterInfo {
            guid: "{11111111-2222-3333-4444-555555555555}".to_string(),
            name: "以太网".to_string(),
            description: "Intel(R) Ethernet Controller I225-V".to_string(),
            if_index: 12,
            adapter_type: AdapterType::Ethernet,
            status: LinkStatus::Up,
            mac_address: "A8-A1-59-2B-7C-04".to_string(),
            link_speed_bps: 1_000_000_000,
            mtu: 1500,
            dhcp_enabled: false,
            dhcp_server: String::new(),
            lease_obtained: None,
            lease_expires: None,
        };
        let wifi = AdapterInfo {
            guid: "{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}".to_string(),
            name: "WLAN".to_string(),
            description: "Intel(R) Wi-Fi 6E AX211 160MHz".to_string(),
            if_index: 18,
            adapter_type: AdapterType::WiFi,
            status: LinkStatus::Up,
            mac_address: "3C-58-C2-88-10-F1".to_string(),
            link_speed_bps: 1_200_000_000,
            mtu: 1500,
            dhcp_enabled: true,
            dhcp_server: "192.168.1.1".to_string(),
            lease_obtained: Some("2026-12-30 09:00:00".to_string()),
            lease_expires: Some("2026-12-31 09:00:00".to_string()),
        };

        let mut snapshots = HashMap::new();
        snapshots.insert(
            eth.guid.clone(),
            AdapterSnapshot {
                adapter: Some(eth.clone()),
                settings: NetConfig {
                    name: String::new(),
                    dhcp: false,
                    addresses: vec![
                        Address::new("192.168.10.100", "255.255.255.0"),
                        Address::new("192.168.20.100", "255.255.255.0"),
                    ],
                    gateway: "192.168.10.1".to_string(),
                    dns: vec!["223.5.5.5".to_string(), "114.114.114.114".to_string()],
                },
                warning: String::new(),
                live_ipv4: vec![
                    Address::new("192.168.10.100", "255.255.255.0"),
                    Address::new("192.168.20.100", "255.255.255.0"),
                ],
                live_ipv6: vec!["fe80::a8a1:59ff:fe2b:7c04/64".to_string()],
                live_gateways: vec!["192.168.10.1".to_string()],
                live_dns: vec!["223.5.5.5".to_string(), "114.114.114.114".to_string()],
                connected: true,
                duplicate: false,
                pending_address: false,
            },
        );
        snapshots.insert(
            wifi.guid.clone(),
            AdapterSnapshot {
                adapter: Some(wifi.clone()),
                settings: NetConfig::builtin_dhcp(),
                warning: String::new(),
                live_ipv4: vec![Address::new("192.168.1.42", "255.255.255.0")],
                live_ipv6: vec!["fe80::3c58:c2ff:fe88:10f1/64".to_string()],
                live_gateways: vec!["192.168.1.1".to_string()],
                live_dns: vec!["192.168.1.1".to_string()],
                connected: true,
                duplicate: false,
                pending_address: false,
            },
        );

        Self {
            adapters: Mutex::new(vec![eth, wifi]),
            snapshots: Mutex::new(snapshots),
            fail_next_op: Mutex::new(None),
            simulate_duplicate: Mutex::new(false),
        }
    }
}

impl NetworkBackend for MockNetworkBackend {
    fn list_adapters(&self) -> Result<Vec<AdapterInfo>, String> {
        Ok(self.adapters.lock().unwrap().clone())
    }

    fn read_snapshot(&self, adapter: &AdapterInfo) -> Result<AdapterSnapshot, String> {
        let mut snap = self
            .snapshots
            .lock()
            .unwrap()
            .get(&adapter.guid)
            .cloned()
            .ok_or_else(|| "网卡不存在".to_string())?;
        snap.duplicate = *self.simulate_duplicate.lock().unwrap();
        Ok(snap)
    }

    fn run_netsh(&self, adapter: &AdapterInfo, operation: &str, args: &str) -> Result<(), String> {
        if let Some(err) = self.fail_next_op.lock().unwrap().take() {
            return Err(err);
        }
        let mut map = self.snapshots.lock().unwrap();
        let snap = map
            .get_mut(&adapter.guid)
            .ok_or_else(|| "网卡不存在".to_string())?;

        match operation {
            "set address" => {
                if args.contains("source=dhcp") {
                    snap.settings.dhcp = true;
                    snap.settings.addresses.clear();
                    snap.settings.gateway.clear();
                    snap.live_ipv4 = vec![Address::new("192.168.1.88", "255.255.255.0")];
                    snap.live_gateways = vec!["192.168.1.1".to_string()];
                } else {
                    let ip = extract_kv(args, "address=").unwrap_or_default();
                    let mask = extract_kv(args, "mask=").unwrap_or_default();
                    let gw = extract_kv(args, "gateway=").unwrap_or_default();
                    snap.settings.dhcp = false;
                    snap.settings.addresses = vec![Address::new(ip.clone(), mask.clone())];
                    snap.settings.gateway = if gw == "none" { String::new() } else { gw.clone() };
                    snap.live_ipv4 = snap.settings.addresses.clone();
                    snap.live_gateways = if snap.settings.gateway.is_empty() {
                        vec![]
                    } else {
                        vec![snap.settings.gateway.clone()]
                    };
                }
            }
            "add address" => {
                let ip = extract_kv(args, "address=").unwrap_or_default();
                let mask = extract_kv(args, "mask=").unwrap_or_default();
                snap.settings.addresses.push(Address::new(ip, mask));
                snap.live_ipv4 = snap.settings.addresses.clone();
            }
            "set dnsservers" => {
                if args.contains("source=dhcp") {
                    snap.settings.dns.clear();
                    snap.live_dns = vec!["192.168.1.1".to_string()];
                } else if let Some(dns) = extract_kv(args, "address=") {
                    snap.settings.dns = vec![dns];
                    snap.live_dns = snap.settings.dns.clone();
                }
            }
            "add dnsservers" => {
                if let Some(dns) = extract_kv(args, "address=") {
                    snap.settings.dns.push(dns);
                    snap.live_dns = snap.settings.dns.clone();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn set_adapter_enabled(&self, adapter: &AdapterInfo, enabled: bool) -> Result<(), String> {
        let mut list = self.adapters.lock().unwrap();
        if let Some(a) = list.iter_mut().find(|a| a.guid == adapter.guid) {
            a.status = if enabled {
                LinkStatus::Up
            } else {
                LinkStatus::Disabled
            };
        }
        if let Some(snap) = self.snapshots.lock().unwrap().get_mut(&adapter.guid) {
            snap.connected = enabled;
            if let Some(info) = &mut snap.adapter {
                info.status = if enabled {
                    LinkStatus::Up
                } else {
                    LinkStatus::Disabled
                };
            }
        }
        Ok(())
    }

    fn dhcp_release(&self, _adapter: &AdapterInfo) -> Result<String, String> {
        Ok("已释放 DHCP 租约。".to_string())
    }

    fn dhcp_renew(&self, _adapter: &AdapterInfo) -> Result<String, String> {
        Ok("已续约 DHCP 地址。".to_string())
    }

    fn flush_dns(&self) -> Result<String, String> {
        Ok("已成功刷新 DNS 解析缓存。".to_string())
    }

    fn read_arp_table(&self, _adapters: &[AdapterInfo]) -> Result<Vec<ArpEntry>, String> {
        Ok(vec![
            ArpEntry {
                if_index: 12,
                adapter_name: "以太网".to_string(),
                ip: "192.168.10.1".to_string(),
                mac: "00-1B-1B-44-A0-01".to_string(),
                entry_type: "动态".to_string(),
            },
            ArpEntry {
                if_index: 12,
                adapter_name: "以太网".to_string(),
                ip: "192.168.20.1".to_string(),
                mac: "BC-AD-28-91-0F-12".to_string(),
                entry_type: "动态".to_string(),
            },
        ])
    }

    fn ping(&self, target: &str, count: u32, _timeout_ms: u32) -> Result<PingSummary, String> {
        let hops = (1..=count.max(1))
            .map(|seq| PingHop {
                seq,
                success: true,
                rtt_ms: Some(1 + (seq % 3)),
                ttl: Some(64),
                message: format!("来自 {target} 的回复: 字节=32 时间={}ms TTL=64", 1 + (seq % 3)),
            })
            .collect();
        Ok(PingSummary {
            target: target.to_string(),
            sent: count.max(1),
            received: count.max(1),
            min_ms: Some(1),
            avg_ms: Some(2),
            max_ms: Some(3),
            hops,
        })
    }
}

fn extract_kv(args: &str, key: &str) -> Option<String> {
    args.split_whitespace()
        .find_map(|tok| tok.strip_prefix(key).map(String::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::apply_config;

    #[test]
    fn test_apply_multi_ip_and_append() {
        let backend = MockNetworkBackend::with_demo_data();
        let adapter = backend.list_adapters().unwrap()[0].clone();
        let before = backend.read_snapshot(&adapter).unwrap().settings;

        let mut target = before.clone();
        target
            .addresses
            .push(Address::new("192.168.30.100", "/24"));

        let mut saved_backup = None;
        let changed = apply_config(&backend, &adapter, before.clone(), target, false, 0, |b| {
            saved_backup = Some(b);
            Ok(())
        })
        .unwrap();

        assert!(changed);
        assert!(saved_backup.is_some());
        let after = backend.read_snapshot(&adapter).unwrap().settings;
        assert_eq!(after.addresses.len(), 3);
    }

    #[test]
    fn test_rollback_on_failure() {
        let backend = MockNetworkBackend::with_demo_data();
        let adapter = backend.list_adapters().unwrap()[0].clone();
        let before = backend.read_snapshot(&adapter).unwrap().settings;

        let target = NetConfig {
            name: "PLC".into(),
            dhcp: false,
            addresses: vec![Address::new("10.0.0.50", "/24")],
            gateway: "10.0.0.1".into(),
            dns: vec!["8.8.8.8".into()],
        };

        *backend.fail_next_op.lock().unwrap() = Some("模拟 netsh 失败".to_string());
        let err = apply_config(&backend, &adapter, before.clone(), target, false, 0, |_| {
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("已自动恢复原配置"));
        let after = backend.read_snapshot(&adapter).unwrap().settings;
        assert!(after.matches_full(&before));
    }
}
