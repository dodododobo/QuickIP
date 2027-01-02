use crate::model::ipv4;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Address {
    #[serde(rename = "IP", alias = "ip", default)]
    pub ip: String,
    #[serde(rename = "Mask", alias = "mask", default)]
    pub mask: String,
}

impl Address {
    pub fn new(ip: impl Into<String>, mask: impl Into<String>) -> Self {
        Self {
            ip: ip.into(),
            mask: mask.into(),
        }
    }

    pub fn cidr(&self) -> String {
        match ipv4::prefix_from_mask(&self.mask) {
            Ok(prefix) => format!("{}/{}", self.ip, prefix),
            Err(_) => {
                if let Ok(norm) = ipv4::normalize_mask(&self.mask) {
                    if let Ok(prefix) = ipv4::prefix_from_mask(&norm) {
                        return format!("{}/{}", self.ip, prefix);
                    }
                }
                format!("{}/{}", self.ip, self.mask)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NetConfig {
    #[serde(rename = "Name", alias = "name", default)]
    pub name: String,
    #[serde(rename = "Dhcp", alias = "dhcp", default)]
    pub dhcp: bool,
    #[serde(rename = "Addresses", alias = "addresses", default)]
    pub addresses: Vec<Address>,
    #[serde(rename = "Gateway", alias = "gateway", default)]
    pub gateway: String,
    #[serde(rename = "Dns", alias = "dns", default)]
    pub dns: Vec<String>,
    #[serde(
        rename = "BoundAdapterGuid",
        alias = "bound_adapter_guid",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub bound_adapter_guid: String,
    #[serde(
        rename = "BoundAdapterName",
        alias = "bound_adapter_name",
        default,
        skip_serializing_if = "String::is_empty"
    )]
    pub bound_adapter_name: String,
}

impl NetConfig {
    pub fn builtin_dhcp() -> Self {
        Self {
            name: "自动获取".to_string(),
            dhcp: true,
            addresses: Vec::new(),
            gateway: String::new(),
            dns: Vec::new(),
            bound_adapter_guid: String::new(),
            bound_adapter_name: String::new(),
        }
    }

    pub fn describe(&self, dns_only: bool) -> String {
        let mut lines = Vec::new();
        if !dns_only {
            if self.dhcp {
                lines.push("IPv4   自动获取 (DHCP)".to_string());
                lines.push("网关   自动获取".to_string());
            } else {
                let addrs: Vec<String> = self.addresses.iter().map(Address::cidr).collect();
                lines.push(format!("IPv4   {}", addrs.join("、")));
                lines.push(format!(
                    "网关   {}",
                    if self.gateway.is_empty() {
                        "无"
                    } else {
                        &self.gateway
                    }
                ));
            }
        }
        lines.push(format!(
            "DNS    {}",
            if self.dns.is_empty() {
                "自动获取".to_string()
            } else {
                self.dns.join("、")
            }
        ));
        lines.join("\n")
    }

    /// Validates and normalizes subnet masks in place.
    pub fn validate(&mut self, dns_only: bool) -> Result<(), String> {
        let mut dns_seen = HashSet::new();
        for server in &mut self.dns {
            *server = server.trim().to_string();
            ipv4::parse_usable(server, "DNS")?;
            if !dns_seen.insert(server.clone()) {
                return Err("DNS 服务器地址重复。".to_string());
            }
        }
        if dns_only {
            return Ok(());
        }
        self.gateway = self.gateway.trim().to_string();
        if self.dhcp {
            if !self.addresses.is_empty() || !self.gateway.is_empty() {
                return Err("检测到 DHCP 与静态配置共存，无法安全替换。".to_string());
            }
            return Ok(());
        }
        if self.addresses.is_empty() {
            return Err("请填写至少一个静态 IPv4 地址。".to_string());
        }

        let mut seen = HashSet::new();
        let mut gateway_fits = self.gateway.is_empty();
        let gateway_u32 = if gateway_fits {
            0
        } else {
            ipv4::parse_usable(&self.gateway, "网关")?
        };

        for row in &mut self.addresses {
            row.ip = row.ip.trim().to_string();
            row.mask = row.mask.trim().to_string();
            let ip = ipv4::parse_usable(&row.ip, "IP 地址")?;
            if !seen.insert(row.ip.clone()) {
                return Err(format!("IP 地址重复：{}", row.ip));
            }
            row.mask = ipv4::normalize_mask(&row.mask)?;
            let mask = ipv4::parse_number(&row.mask, "子网掩码")?;
            if !ipv4::is_host(ip, mask) {
                return Err(format!(
                    "{} 是网络地址或广播地址，请填写主机地址。",
                    row.ip
                ));
            }
            if gateway_u32 != 0 && gateway_u32 == ip {
                return Err("网关不能与本机 IP 相同。".to_string());
            }
            if gateway_u32 != 0
                && ipv4::same_subnet(ip, gateway_u32, mask)
                && ipv4::is_host(gateway_u32, mask)
            {
                gateway_fits = true;
            }
        }

        if !gateway_fits {
            return Err("网关必须是其中一个网段内的有效主机地址。".to_string());
        }
        Ok(())
    }

    pub fn same_ip(&self, other: &NetConfig) -> bool {
        if self.dhcp != other.dhcp || self.gateway != other.gateway {
            return false;
        }
        let mut left: Vec<String> = self.addresses.iter().map(Address::cidr).collect();
        let mut right: Vec<String> = other.addresses.iter().map(Address::cidr).collect();
        left.sort();
        right.sort();
        left == right
    }

    pub fn matches_full(&self, other: &NetConfig) -> bool {
        self.same_ip(other) && self.dns == other.dns
    }

    pub fn is_bound_mismatch(&self, current_guid: &str) -> bool {
        !self.bound_adapter_guid.trim().is_empty()
            && !self
                .bound_adapter_guid
                .trim()
                .eq_ignore_ascii_case(current_guid.trim())
    }

    pub fn bound_display_name(&self) -> &str {
        if !self.bound_adapter_name.trim().is_empty() {
            self.bound_adapter_name.trim()
        } else {
            self.bound_adapter_guid.trim()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    #[serde(rename = "Previous", alias = "previous")]
    pub previous: NetConfig,
    #[serde(rename = "DnsOnly", alias = "dns_only", default)]
    pub dns_only: bool,
}

#[derive(Debug, Clone)]
pub struct Storage {
    folder: PathBuf,
}

impl Storage {
    pub const LEGACY_FOLDER: &'static str = "FieldIP";
    pub const PROFILES_FILE: &'static str = "profiles.json";
    pub const SETTINGS_FILE: &'static str = "settings.json";

    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn open_default() -> Self {
        let base = default_local_data_dir();
        Self::open_with_base(&base)
    }

    pub fn open_with_base(local_data: &Path) -> Self {
        let target = local_data.join("QuickIP");
        let legacy = local_data.join(Self::LEGACY_FOLDER);
        if target.exists() || !legacy.exists() {
            return Self::new(target);
        }

        let staging = local_data.join(format!(
            "QuickIP-import-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        if fs::create_dir_all(&staging).is_ok() {
            if let Ok(entries) = fs::read_dir(&legacy) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    let lower = name.to_ascii_lowercase();
                    let is_backup = lower.starts_with("previous-") && lower.ends_with(".json");
                    if is_backup || lower == "profiles.json" || lower == "settings.json" {
                        let _ = fs::copy(&path, staging.join(name));
                    }
                }
            }
            if fs::rename(&staging, &target).is_err() {
                let _ = fs::remove_dir_all(&staging);
            }
        }
        Self::new(target)
    }

    #[allow(dead_code)]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn backup_filename(adapter_guid_n: &str) -> String {
        let clean: String = adapter_guid_n
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        format!("previous-{}.json", clean.to_ascii_lowercase())
    }

    pub fn read<T: for<'de> Deserialize<'de>>(&self, file: &str) -> Result<Option<T>, String> {
        let path = self.folder.join(file);
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path).map_err(|e| format!("读取 {file} 失败：{e}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        let parsed =
            serde_json::from_str(trimmed).map_err(|e| format!("{file} 格式无效：{e}"))?;
        Ok(Some(parsed))
    }

    pub fn write<T: Serialize>(&self, file: &str, data: &T) -> Result<(), String> {
        fs::create_dir_all(&self.folder).map_err(|e| format!("创建数据目录失败：{e}"))?;
        let path = self.folder.join(file);
        let temp = self.folder.join(format!(
            "{}.{}.tmp",
            file,
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let json = serde_json::to_string_pretty(data)
            .map_err(|e| format!("序列化 {file} 失败：{e}"))?;
        fs::write(&temp, json).map_err(|e| format!("写入临时文件失败：{e}"))?;
        if let Err(err) = fs::rename(&temp, &path) {
            // On Windows, rename fails if target exists; remove target first then rename.
            let _ = fs::remove_file(&path);
            if let Err(err2) = fs::rename(&temp, &path) {
                let _ = fs::remove_file(&temp);
                return Err(format!("替换 {file} 失败：{err} / {err2}"));
            }
        }
        Ok(())
    }

    pub fn export_profiles_to(&self, dest: &Path, profiles: &[NetConfig]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(profiles)
            .map_err(|e| format!("序列化方案失败：{e}"))?;
        fs::write(dest, json).map_err(|e| format!("导出方案失败：{e}"))
    }

    pub fn import_profiles_from(&self, src: &Path) -> Result<Vec<NetConfig>, String> {
        let raw = fs::read_to_string(src).map_err(|e| format!("读取导入文件失败：{e}"))?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        let mut imported: Vec<NetConfig> =
            serde_json::from_str(trimmed).map_err(|e| format!("导入文件格式无效：{e}"))?;
        for profile in &mut imported {
            if profile.name.trim().is_empty() {
                return Err("导入文件中存在名称为空的方案。".to_string());
            }
            profile.validate(false)?;
        }
        Ok(imported)
    }
}

fn default_local_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local").join("share");
    }
    PathBuf::from(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v1_json_compatibility() {
        let v1_json = r#"[
            {
                "Name": "产线 A",
                "Dhcp": false,
                "Addresses": [
                    {"IP": "192.168.10.100", "Mask": "255.255.255.0"},
                    {"IP": "192.168.20.100", "Mask": "/24"}
                ],
                "Gateway": "192.168.10.1",
                "Dns": ["223.5.5.5", "114.114.114.114"]
            }
        ]"#;
        let mut profiles: Vec<NetConfig> = serde_json::from_str(v1_json).unwrap();
        assert_eq!(profiles.len(), 1);
        profiles[0].validate(false).unwrap();
        assert_eq!(profiles[0].addresses[1].mask, "255.255.255.0");
        assert!(profiles[0].bound_adapter_guid.is_empty());
    }

    #[test]
    fn test_gateway_validation() {
        let mut cfg = NetConfig {
            name: "bad".into(),
            dhcp: false,
            addresses: vec![Address::new("192.168.10.100", "/24")],
            gateway: "192.168.20.1".into(),
            dns: vec![],
            ..Default::default()
        };
        assert!(cfg.validate(false).is_err());
        cfg.gateway = "192.168.10.100".into();
        assert!(cfg.validate(false).is_err());
        cfg.gateway = "192.168.10.1".into();
        assert!(cfg.validate(false).is_ok());
    }

    #[test]
    fn test_adapter_binding_serde_and_mismatch() {
        let unbound = NetConfig {
            name: "通用".into(),
            dhcp: false,
            addresses: vec![Address::new("192.168.10.100", "255.255.255.0")],
            ..Default::default()
        };
        let unbound_json = serde_json::to_string(&unbound).unwrap();
        assert!(!unbound_json.contains("BoundAdapterGuid"));
        assert!(!unbound_json.contains("BoundAdapterName"));
        assert!(!unbound.is_bound_mismatch("{11111111-2222-3333-4444-555555555555}"));

        let bound = NetConfig {
            name: "产线 A".into(),
            dhcp: false,
            addresses: vec![Address::new("192.168.10.100", "255.255.255.0")],
            bound_adapter_guid: "{11111111-2222-3333-4444-555555555555}".into(),
            bound_adapter_name: "以太网".into(),
            ..Default::default()
        };
        let bound_json = serde_json::to_string(&bound).unwrap();
        assert!(bound_json.contains("BoundAdapterGuid"));
        assert!(bound_json.contains("BoundAdapterName"));
        let round_trip: NetConfig = serde_json::from_str(&bound_json).unwrap();
        assert_eq!(round_trip.bound_display_name(), "以太网");
        assert!(!round_trip.is_bound_mismatch("{11111111-2222-3333-4444-555555555555}"));
        assert!(!round_trip.is_bound_mismatch(&"{11111111-2222-3333-4444-555555555555}".to_uppercase()));
        assert!(round_trip.is_bound_mismatch("{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}"));
    }

    #[test]
    fn test_export_import_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "quickip-io-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("profiles.json");
        let storage = Storage::new(dir.clone());
        let profiles = vec![NetConfig {
            name: "PLC".into(),
            dhcp: false,
            addresses: vec![Address::new("192.168.10.100", "/24")],
            gateway: "192.168.10.1".into(),
            dns: vec!["223.5.5.5".into()],
            bound_adapter_guid: "{11111111-2222-3333-4444-555555555555}".into(),
            bound_adapter_name: "以太网".into(),
        }];
        storage.export_profiles_to(&file, &profiles).unwrap();
        let loaded = storage.import_profiles_from(&file).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "PLC");
        assert_eq!(loaded[0].addresses[0].mask, "255.255.255.0");
        assert_eq!(loaded[0].bound_adapter_name, "以太网");
        let _ = fs::remove_dir_all(&dir);
    }
}
