//! Headless CLI silent switching mode (`--apply`, `--adapter`, `--dns-only`, `--list`, `--help`).

use crate::model::{Address, NetConfig, Preferences, Storage};
use crate::network::{apply_config, create_default_backend, NetworkBackend};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    List,
    Apply {
        profile_name: String,
        adapter: Option<String>,
        dns_only: bool,
    },
}

const HELP_TEXT: &str = "\
QuickIP v2.1 - Windows 11 原生 WinUI 3 网络配置工具

用法:
  QuickIP.exe                                               启动图形界面
  QuickIP.exe --tray                                        静默启动到系统托盘
  QuickIP.exe --list                                        列出当前网卡与已保存方案
  QuickIP.exe --apply \"<方案名>\" [--adapter \"<网卡名或GUID>\"] [--dns-only]
                                                            静默应用指定方案
  QuickIP.exe --help                                        显示本帮助信息

退出码:
  0  成功 / 无变化
  1  执行失败或参数错误
  2  未找到指定方案
  3  未找到目标网卡或绑定网卡不可用";

/// Parses command-line arguments. Returns `Ok(None)` when GUI mode should launch (including `--tray`).
pub fn parse_cli_args(args: &[String]) -> Result<Option<CliCommand>, String> {
    let tail = if args.is_empty() { &[] } else { &args[1..] };
    if tail.is_empty() {
        return Ok(None);
    }

    let mut list = false;
    let mut profile_name: Option<String> = None;
    let mut adapter: Option<String> = None;
    let mut dns_only = false;

    let mut i = 0;
    while i < tail.len() {
        let arg = &tail[i];
        if arg == "-h" || arg == "--help" {
            return Ok(Some(CliCommand::Help));
        } else if arg.eq_ignore_ascii_case("--tray") {
            // GUI flag; ignored unless combined with CLI commands.
        } else if arg == "--list" {
            list = true;
        } else if arg == "--dns-only" {
            dns_only = true;
        } else if arg == "--apply" {
            i += 1;
            let val = tail
                .get(i)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "参数 --apply 缺少方案名称。".to_string())?;
            profile_name = Some(val.to_string());
        } else if let Some(val) = arg.strip_prefix("--apply=") {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err("参数 --apply 缺少方案名称。".to_string());
            }
            profile_name = Some(trimmed.to_string());
        } else if arg == "--adapter" {
            i += 1;
            let val = tail
                .get(i)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "参数 --adapter 缺少网卡名称或 GUID。".to_string())?;
            adapter = Some(val.to_string());
        } else if let Some(val) = arg.strip_prefix("--adapter=") {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err("参数 --adapter 缺少网卡名称或 GUID。".to_string());
            }
            adapter = Some(trimmed.to_string());
        } else {
            return Err(format!("未知参数：{arg}。使用 --help 查看用法。"));
        }
        i += 1;
    }

    if list {
        if profile_name.is_some() {
            return Err("参数 --list 不能与 --apply 同时使用。".to_string());
        }
        return Ok(Some(CliCommand::List));
    }

    if let Some(name) = profile_name {
        return Ok(Some(CliCommand::Apply {
            profile_name: name,
            adapter,
            dns_only,
        }));
    }

    if adapter.is_some() || dns_only {
        return Err("参数 --adapter 和 --dns-only 需与 --apply 配合使用。".to_string());
    }

    Ok(None)
}

pub fn execute(cmd: CliCommand) -> i32 {
    let storage = Storage::open_default();
    let backend = create_default_backend();
    let (code, output) = execute_with(cmd, &storage, backend.as_ref());
    if !output.is_empty() {
        if code == 0 {
            println!("{output}");
        } else {
            eprintln!("{output}");
        }
    }
    code
}

pub fn execute_with(
    cmd: CliCommand,
    storage: &Storage,
    backend: &dyn NetworkBackend,
) -> (i32, String) {
    match cmd {
        CliCommand::Help => (0, HELP_TEXT.to_string()),
        CliCommand::List => {
            let adapters = match backend.list_adapters() {
                Ok(list) => list,
                Err(e) => return (1, format!("读取网卡列表失败：{e}")),
            };
            let profiles: Vec<NetConfig> = match storage.read(Storage::PROFILES_FILE) {
                Ok(Some(list)) => list,
                Ok(None) => Vec::new(),
                Err(e) => return (1, e),
            };

            let mut out = String::from("可用网卡:\n");
            if adapters.is_empty() {
                out.push_str("  (未检测到可用网卡)\n");
            } else {
                for a in &adapters {
                    out.push_str(&format!(
                        "  [{}] {} ({}) GUID: {}\n",
                        a.status.label(),
                        a.name,
                        a.description,
                        a.guid
                    ));
                }
            }

            out.push_str("\n可用方案:\n");
            out.push_str("  - 自动获取 (DHCP) [内置]\n");
            for p in &profiles {
                if p.dhcp && p.dns.is_empty() && p.name.trim() == "自动获取" {
                    continue;
                }
                let detail = if p.dhcp {
                    "DHCP".to_string()
                } else {
                    p.addresses
                        .iter()
                        .map(Address::cidr)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let bind = if p.bound_adapter_guid.trim().is_empty() {
                    String::new()
                } else {
                    format!(" [绑定: {}]", p.bound_display_name())
                };
                out.push_str(&format!("  - {} ({detail}){bind}\n", p.name));
            }
            (0, out.trim_end().to_string())
        }
        CliCommand::Apply {
            profile_name,
            adapter,
            dns_only,
        } => {
            let profiles: Vec<NetConfig> = match storage.read(Storage::PROFILES_FILE) {
                Ok(Some(list)) => list,
                Ok(None) => Vec::new(),
                Err(e) => return (1, e),
            };

            let target = profiles
                .iter()
                .find(|p| p.name == profile_name)
                .or_else(|| {
                    profiles
                        .iter()
                        .find(|p| p.name.eq_ignore_ascii_case(&profile_name))
                })
                .cloned()
                .or_else(|| {
                    let norm = profile_name.trim().to_ascii_lowercase();
                    if norm == "自动获取" || norm == "自动获取 (dhcp)" || norm == "dhcp" {
                        Some(NetConfig::builtin_dhcp())
                    } else {
                        None
                    }
                });

            let Some(profile) = target else {
                return (
                    2,
                    format!("未找到名为「{profile_name}」的网络方案。使用 --list 查看可用方案。"),
                );
            };

            let adapters = match backend.list_adapters() {
                Ok(list) => list,
                Err(e) => return (1, format!("读取网卡列表失败：{e}")),
            };
            if adapters.is_empty() {
                return (3, "未检测到可用网卡。".to_string());
            }

            let chosen = if let Some(spec) = adapter {
                let want = spec.trim();
                let Some(found) = adapters
                    .iter()
                    .find(|a| a.guid.eq_ignore_ascii_case(want) || a.name.eq_ignore_ascii_case(want))
                    .cloned()
                else {
                    return (3, format!("未找到指定的网卡「{want}」。"));
                };
                found
            } else if !profile.bound_adapter_guid.trim().is_empty() {
                let bound_guid = profile.bound_adapter_guid.trim();
                let Some(found) = adapters
                    .iter()
                    .find(|a| a.guid.eq_ignore_ascii_case(bound_guid))
                    .cloned()
                else {
                    return (
                        3,
                        format!(
                            "方案绑定的网卡「{}」当前不可用，可使用 --adapter 显式指定。",
                            profile.bound_display_name()
                        ),
                    );
                };
                found
            } else {
                let prefs: Preferences = storage
                    .read(Storage::SETTINGS_FILE)
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                if prefs.remember && !prefs.adapter_id.is_empty() {
                    adapters
                        .iter()
                        .find(|a| a.guid.eq_ignore_ascii_case(&prefs.adapter_id))
                        .or_else(|| adapters.first())
                        .cloned()
                        .unwrap()
                } else {
                    adapters[0].clone()
                }
            };

            let snap = match backend.read_snapshot(&chosen) {
                Ok(s) => s,
                Err(e) => return (1, format!("读取网卡状态失败：{e}")),
            };

            let backup_file = Storage::backup_filename(&chosen.guid);
            match apply_config(
                backend,
                &chosen,
                snap.settings,
                profile.clone(),
                dns_only,
                300,
                |backup| storage.write(&backup_file, &backup),
            ) {
                Ok(true) => (
                    0,
                    format!(
                        "已成功将方案「{}」应用到网卡「{}」。",
                        profile.name, chosen.name
                    ),
                ),
                Ok(false) => (
                    0,
                    format!(
                        "网卡「{}」当前已符合方案「{}」，无需更改。",
                        chosen.name, profile.name
                    ),
                ),
                Err(e) => (1, e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::mock::MockNetworkBackend;
    use std::fs;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_parse_cli_args() {
        assert_eq!(parse_cli_args(&args(&["QuickIP.exe"])).unwrap(), None);
        assert_eq!(
            parse_cli_args(&args(&["QuickIP.exe", "--tray"])).unwrap(),
            None
        );
        assert_eq!(
            parse_cli_args(&args(&["QuickIP.exe", "--help"])).unwrap(),
            Some(CliCommand::Help)
        );
        assert_eq!(
            parse_cli_args(&args(&["QuickIP.exe", "--list"])).unwrap(),
            Some(CliCommand::List)
        );
        assert_eq!(
            parse_cli_args(&args(&[
                "QuickIP.exe",
                "--apply",
                "产线 A",
                "--adapter",
                "以太网",
                "--dns-only"
            ]))
            .unwrap(),
            Some(CliCommand::Apply {
                profile_name: "产线 A".into(),
                adapter: Some("以太网".into()),
                dns_only: true,
            })
        );
        assert_eq!(
            parse_cli_args(&args(&["QuickIP.exe", "--apply=DHCP"])).unwrap(),
            Some(CliCommand::Apply {
                profile_name: "DHCP".into(),
                adapter: None,
                dns_only: false,
            })
        );
        assert!(parse_cli_args(&args(&["QuickIP.exe", "--apply"])).is_err());
        assert!(parse_cli_args(&args(&["QuickIP.exe", "--bogus"])).is_err());
        assert!(parse_cli_args(&args(&["QuickIP.exe", "--dns-only"])).is_err());
    }

    #[test]
    fn test_execute_with_mock_backend() {
        let dir = std::env::temp_dir().join(format!(
            "quickip-cli-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let storage = Storage::new(dir.clone());
        let backend = MockNetworkBackend::with_demo_data();
        let adapters = backend.list_adapters().unwrap();
        let eth = &adapters[0];

        let profile = NetConfig {
            name: "产线 A".into(),
            dhcp: false,
            addresses: vec![Address::new("192.168.50.10", "255.255.255.0")],
            gateway: "192.168.50.1".into(),
            dns: vec!["223.5.5.5".into()],
            bound_adapter_guid: eth.guid.clone(),
            bound_adapter_name: eth.name.clone(),
        };
        storage.write(Storage::PROFILES_FILE, &vec![profile]).unwrap();

        let (code, list_out) = execute_with(CliCommand::List, &storage, &backend);
        assert_eq!(code, 0);
        assert!(list_out.contains("产线 A"));
        assert!(list_out.contains(&eth.name));

        let (code, msg) = execute_with(
            CliCommand::Apply {
                profile_name: "产线 A".into(),
                adapter: None,
                dns_only: false,
            },
            &storage,
            &backend,
        );
        assert_eq!(code, 0, "unexpected error: {msg}");
        let snap = backend.read_snapshot(eth).unwrap();
        assert_eq!(snap.settings.addresses[0].ip, "192.168.50.10");

        let (missing_code, _) = execute_with(
            CliCommand::Apply {
                profile_name: "不存在".into(),
                adapter: None,
                dns_only: false,
            },
            &storage,
            &backend,
        );
        assert_eq!(missing_code, 2);

        let (bad_adapter_code, _) = execute_with(
            CliCommand::Apply {
                profile_name: "DHCP".into(),
                adapter: Some("不存在的网卡".into()),
                dns_only: false,
            },
            &storage,
            &backend,
        );
        assert_eq!(bad_adapter_code, 3);

        // Missing bound adapter should exit 3 when --adapter is omitted
        let orphan_profile = NetConfig {
            name: "离线绑定".into(),
            dhcp: true,
            bound_adapter_guid: "{DEAD-BEEF}".into(),
            bound_adapter_name: "USB 扩展坞".into(),
            ..Default::default()
        };
        storage
            .write(Storage::PROFILES_FILE, &vec![orphan_profile])
            .unwrap();
        let (orphan_code, orphan_msg) = execute_with(
            CliCommand::Apply {
                profile_name: "离线绑定".into(),
                adapter: None,
                dns_only: false,
            },
            &storage,
            &backend,
        );
        assert_eq!(orphan_code, 3);
        assert!(orphan_msg.contains("USB 扩展坞"));

        let _ = fs::remove_dir_all(&dir);
    }
}
