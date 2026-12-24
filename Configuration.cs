using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Web.Script.Serialization;

namespace QuickIP
{
    public sealed class Address
    {
        public string IP { get; set; }
        public string Mask { get; set; }

        public override string ToString()
        {
            return IP + "/" + IPv4.Prefix(Mask);
        }
    }

    public sealed class Config
    {
        public string Name { get; set; }
        public bool Dhcp { get; set; }
        public List<Address> Addresses { get; set; }
        public string Gateway { get; set; }
        public List<string> Dns { get; set; }

        public Config()
        {
            Name = Gateway = "";
            Addresses = new List<Address>();
            Dns = new List<string>();
        }

        public string Describe(bool dnsOnly)
        {
            var lines = new List<string>();
            if (!dnsOnly)
            {
                lines.Add(Dhcp ? "IPv4   自动获取 (DHCP)" :
                    "IPv4   " + string.Join("、", Addresses));
                lines.Add("网关   " + (Dhcp ? "自动获取" : Gateway == "" ? "无" : Gateway));
            }
            lines.Add("DNS   " + (Dns.Count == 0 ? "自动获取" : string.Join("、", Dns)));
            return string.Join(Environment.NewLine, lines);
        }

        public void Validate(bool dnsOnly)
        {
            if (Dns == null || Addresses == null || Gateway == null)
                throw new InvalidDataException("配置缺少必需字段。");
            foreach (string server in Dns) IPv4.Parse(server, "DNS");
            if (Dns.Distinct().Count() != Dns.Count)
                throw new FormatException("DNS 服务器地址重复。");
            if (dnsOnly) return;
            if (Dhcp)
            {
                if (Addresses.Count != 0 || Gateway != "")
                    throw new FormatException("检测到 DHCP 与静态配置共存，无法安全替换。");
                return;
            }
            if (Addresses.Count == 0)
                throw new FormatException("请填写至少一个静态 IPv4 地址。");
            var seen = new HashSet<string>();
            bool gatewayFits = Gateway == "";
            uint gateway = gatewayFits ? 0 : IPv4.Parse(Gateway, "网关");
            foreach (var row in Addresses)
            {
                if (row == null) throw new FormatException("地址行缺失。");
                uint ip = IPv4.Parse(row.IP, "IP 地址");
                if (!seen.Add(row.IP)) throw new FormatException("IP 地址重复：" + row.IP);
                row.Mask = IPv4.NormalizeMask(row.Mask);
                uint mask = IPv4.Number(row.Mask, "子网掩码");
                if (!IPv4.IsHost(ip, mask))
                    throw new FormatException(row.IP + " 是网络地址或广播地址，请填写主机地址。");
                if (gateway == ip) throw new FormatException("网关不能与本机 IP 相同。");
                if ((ip & mask) == (gateway & mask) && IPv4.IsHost(gateway, mask))
                    gatewayFits = true;
            }
            if (!gatewayFits) throw new FormatException("网关必须是其中一个网段内的有效主机地址。");
        }

        public bool SameIP(Config other)
        {
            return Dhcp == other.Dhcp && Gateway == other.Gateway &&
                Addresses.Select(a => a.ToString()).OrderBy(s => s)
                    .SequenceEqual(other.Addresses.Select(a => a.ToString()).OrderBy(s => s));
        }
    }

    internal static class IPv4
    {
        public static uint Number(string value, string label)
        {
            var error = new FormatException(label + "格式错误，请使用四段十进制数字。");
            if (string.IsNullOrEmpty(value)) throw error;
            string[] parts = value.Split('.');
            if (parts.Length != 4) throw error;
            uint result = 0;
            foreach (var part in parts)
            {
                byte octet;
                if (!byte.TryParse(part, NumberStyles.None, CultureInfo.InvariantCulture, out octet)
                    || octet.ToString(CultureInfo.InvariantCulture) != part) throw error;
                result = (result << 8) | octet;
            }
            return result;
        }

        public static uint Parse(string value, string label)
        {
            uint ip = Number(value, label);
            uint first = ip >> 24;
            if (first == 0 || first >= 224 || (first == 127 && label != "DNS"))
                throw new FormatException(label + "不可用：" + value);
            return ip;
        }

        public static bool IsHost(uint ip, uint mask)
        {
            return ~mask <= 1 || ((ip & ~mask) != 0 && (ip & ~mask) != ~mask);
        }

        public static int Prefix(string mask)
        {
            uint bits = Number(mask, "子网掩码");
            if (bits == 0 || (~bits & (~bits + 1)) != 0)
                throw new FormatException("子网掩码应连续，例如 255.255.255.0 或 /24。");
            int prefix = 0;
            while (bits != 0)
            {
                prefix++;
                bits <<= 1;
            }
            return prefix;
        }

        public static string NormalizeMask(string value)
        {
            int prefix;
            if (!string.IsNullOrEmpty(value) && int.TryParse(value.StartsWith("/") ?
                value.Substring(1) : value, NumberStyles.None, CultureInfo.InvariantCulture, out prefix))
            {
                if (prefix < 1 || prefix > 32) throw new FormatException("前缀长度应在 1 至 32 之间。");
                uint bits = uint.MaxValue << (32 - prefix);
                return string.Join(".", new[] { bits >> 24, (bits >> 16) & 255, (bits >> 8) & 255, bits & 255 });
            }
            Prefix(value);
            return value;
        }
    }

    public sealed class Backup
    {
        public Config Previous { get; set; }
        public bool DnsOnly { get; set; }
    }

    internal sealed class Storage
    {
        internal const string LegacyFolder = "FieldIP";
        readonly string folder;
        public Storage(string path) { folder = path; }

        public static Storage Open(string localData)
        {
            string target = Path.Combine(localData, "QuickIP");
            string legacy = Path.Combine(localData, LegacyFolder);
            if (Directory.Exists(target) || !Directory.Exists(legacy)) return new Storage(target);

            // Publish the full set together, so a failed import can be retried at launch.
            string staging = target + "-import-" + Guid.NewGuid().ToString("N");
            Directory.CreateDirectory(staging);
            try
            {
                foreach (string path in Directory.EnumerateFiles(legacy, "*.json"))
                {
                    string file = Path.GetFileName(path);
                    string stem = Path.GetFileNameWithoutExtension(file);
                    Guid adapter;
                    const string prefix = "previous-";
                    bool backup = stem.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) &&
                        Guid.TryParseExact(stem.Substring(prefix.Length), "N", out adapter);
                    if (backup || file.Equals("profiles.json", StringComparison.OrdinalIgnoreCase) ||
                        file.Equals("settings.json", StringComparison.OrdinalIgnoreCase))
                        File.Copy(path, Path.Combine(staging, file));
                }
                Directory.Move(staging, target);
            }
            finally
            {
                if (Directory.Exists(staging))
                {
                    foreach (var file in Directory.EnumerateFiles(staging)) File.Delete(file);
                    Directory.Delete(staging);
                }
            }
            return new Storage(target);
        }

        public T Read<T>(string file) where T : class
        {
            string path = Path.Combine(folder, file);
            try
            {
                var data = new JavaScriptSerializer().Deserialize<T>(File.ReadAllText(path, Encoding.UTF8));
                if (data == null) throw new InvalidDataException(file + " 内容无效。");
                return data;
            }
            catch (FileNotFoundException) { return null; }
            catch (DirectoryNotFoundException) { return null; }
        }

        public void Write(string file, object data)
        {
            Directory.CreateDirectory(folder);
            string path = Path.Combine(folder, file);
            string temp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllText(temp, new JavaScriptSerializer().Serialize(data), Encoding.UTF8);
                if (File.Exists(path)) File.Replace(temp, path, null);
                else File.Move(temp, path);
            }
            finally { if (File.Exists(temp)) File.Delete(temp); }
        }
    }
}
