//! IPv4 address parsing, subnet mask / prefix normalization, and host validation.

pub fn parse_number(value: &str, label: &str) -> Result<u32, String> {
    let err = || format!("{label}格式错误，请使用四段十进制数字。");
    if value.is_empty() {
        return Err(err());
    }
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 4 {
        return Err(err());
    }
    let mut result: u32 = 0;
    for part in parts {
        let octet: u8 = part.parse().map_err(|_| err())?;
        // Reject leading zeros such as "010" to match strict canonical IPv4 formatting.
        if octet.to_string() != part {
            return Err(err());
        }
        result = (result << 8) | (octet as u32);
    }
    Ok(result)
}

pub fn parse_usable(value: &str, label: &str) -> Result<u32, String> {
    let ip = parse_number(value, label)?;
    let first = ip >> 24;
    if first == 0 || first >= 224 || (first == 127 && label != "DNS") {
        return Err(format!("{label}不可用：{value}"));
    }
    Ok(ip)
}

pub fn is_host(ip: u32, mask: u32) -> bool {
    let host_mask = !mask;
    host_mask <= 1 || ((ip & host_mask) != 0 && (ip & host_mask) != host_mask)
}

pub fn prefix_from_mask(mask: &str) -> Result<u8, String> {
    let bits = parse_number(mask, "子网掩码")?;
    let inv = !bits;
    if bits == 0 || (inv & inv.wrapping_add(1)) != 0 {
        return Err("子网掩码应连续，例如 255.255.255.0 或 /24。".to_string());
    }
    Ok(bits.leading_ones() as u8)
}

pub fn mask_from_prefix(prefix: u8) -> Result<String, String> {
    if !(1..=32).contains(&prefix) {
        return Err("前缀长度应在 1 至 32 之间。".to_string());
    }
    let bits: u32 = if prefix == 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix)
    };
    Ok(format_u32(bits))
}

pub fn normalize_mask(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if !trimmed.is_empty() {
        let candidate = trimmed.strip_prefix('/').unwrap_or(trimmed);
        if !candidate.contains('.') {
            if let Ok(prefix) = candidate.parse::<u8>() {
                return mask_from_prefix(prefix);
            }
            if candidate.chars().all(|c| c.is_ascii_digit()) {
                return Err("前缀长度应在 1 至 32 之间。".to_string());
            }
        }
    }
    prefix_from_mask(trimmed)?;
    Ok(trimmed.to_string())
}

pub fn format_u32(ip: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (ip >> 24) & 0xFF,
        (ip >> 16) & 0xFF,
        (ip >> 8) & 0xFF,
        ip & 0xFF
    )
}

pub fn same_subnet(ip1: u32, ip2: u32, mask: u32) -> bool {
    (ip1 & mask) == (ip2 & mask)
}

/// Parses a `/24` CIDR subnet (or bare IPv4 address assumed `/24`) and returns `(network_base_u32, "a.b.c.0/24")`.
pub fn parse_cidr_24_base(input: &str) -> Result<(u32, String), String> {
    let trimmed = input.trim();
    let ip_str = if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        if prefix_part.trim() != "24" {
            return Err("目前仅支持 /24 网段快扫（例如 192.168.10.0/24）。".to_string());
        }
        ip_part.trim()
    } else {
        trimmed
    };
    let ip = parse_number(ip_str, "网段")?;
    let first = ip >> 24;
    if first == 0 || first >= 224 || first == 127 {
        return Err(format!("网段不可用：{input}"));
    }
    let base = ip & 0xFFFF_FF00;
    Ok((base, format!("{}/24", format_u32(base))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mask_normalization() {
        assert_eq!(normalize_mask("/24").unwrap(), "255.255.255.0");
        assert_eq!(normalize_mask("24").unwrap(), "255.255.255.0");
        assert_eq!(normalize_mask("255.255.0.0").unwrap(), "255.255.0.0");
        assert_eq!(normalize_mask("/32").unwrap(), "255.255.255.255");
        assert!(normalize_mask("/0").is_err());
        assert!(normalize_mask("/33").is_err());
        assert!(normalize_mask("255.0.255.0").is_err());
    }

    #[test]
    fn test_host_and_usable_checks() {
        let ip = parse_usable("192.168.10.100", "IP 地址").unwrap();
        let mask = parse_number("255.255.255.0", "子网掩码").unwrap();
        assert!(is_host(ip, mask));
        assert!(!is_host(parse_number("192.168.10.0", "IP").unwrap(), mask));
        assert!(!is_host(parse_number("192.168.10.255", "IP").unwrap(), mask));
        assert!(parse_usable("127.0.0.1", "IP 地址").is_err());
        assert!(parse_usable("127.0.0.1", "DNS").is_ok());
        assert!(parse_usable("192.168.01.1", "IP 地址").is_err());
    }

    #[test]
    fn test_parse_cidr_24_base() {
        let (base, label) = parse_cidr_24_base("192.168.10.0/24").unwrap();
        assert_eq!(label, "192.168.10.0/24");
        assert_eq!(format_u32(base), "192.168.10.0");

        let (base2, label2) = parse_cidr_24_base(" 192.168.10.100/24 ").unwrap();
        assert_eq!(label2, "192.168.10.0/24");
        assert_eq!(base2, base);

        let (base3, label3) = parse_cidr_24_base("10.0.5.42").unwrap();
        assert_eq!(label3, "10.0.5.0/24");
        assert_eq!(format_u32(base3), "10.0.5.0");

        assert!(parse_cidr_24_base("192.168.10.0/16").is_err());
        assert!(parse_cidr_24_base("127.0.0.0/24").is_err());
        assert!(parse_cidr_24_base("not-an-ip").is_err());
    }
}
