using Microsoft.Win32;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Threading;

namespace QuickIP
{
    internal sealed class Adapter
    {
        public Guid Id;
        public string Name;
        public string Model;
        public bool Up;
        public int Index;

        public override string ToString() { return Name + "   ·   " + Model; }

        public static List<Adapter> All()
        {
            var cards = new List<Adapter>();
            foreach (var nic in NetworkInterface.GetAllNetworkInterfaces())
            {
                Guid id;
                if (nic.NetworkInterfaceType == NetworkInterfaceType.Loopback ||
                    nic.NetworkInterfaceType == NetworkInterfaceType.Tunnel ||
                    !nic.Supports(NetworkInterfaceComponent.IPv4) || !Guid.TryParse(nic.Id, out id)) continue;
                var v4 = nic.GetIPProperties().GetIPv4Properties();
                if (v4 == null || v4.Index <= 0) continue;
                cards.Add(new Adapter { Id = id, Name = nic.Name, Model = nic.Description,
                    Index = v4.Index, Up = nic.OperationalStatus == OperationalStatus.Up });
            }
            return cards.OrderByDescending(c => c.Up).ThenBy(c => c.Index).ToList();
        }
    }

    internal sealed class Snapshot
    {
        public Config Settings = new Config();
        public string Warning = "";
        public string[] LiveIPs = new string[0];
        public string[] LiveDns = new string[0];
        public string[] LiveGateways = new string[0];
        public bool Connected;
        public bool Duplicate;
        public bool PendingAddress;

        public void Check(bool dnsOnly)
        {
            if (!dnsOnly && Warning != "") throw new InvalidOperationException(Warning);
            Settings.Validate(dnsOnly);
        }
    }

    internal interface INetwork
    {
        Snapshot Read();
        void Run(string operation, string arguments);
    }

    internal sealed class WindowsNetwork : INetwork
    {
        readonly Adapter card;
        public WindowsNetwork(Adapter adapter) { card = adapter; }

        NetworkInterface Find()
        {
            var nic = NetworkInterface.GetAllNetworkInterfaces()
                .FirstOrDefault(n => string.Equals(n.Id, card.Id.ToString("B"), StringComparison.OrdinalIgnoreCase));
            if (nic == null || nic.GetIPProperties().GetIPv4Properties().Index != card.Index)
                throw new InvalidOperationException("网卡已移除或编号已变化，请刷新网卡列表。");
            return nic;
        }

        static string[] Values(RegistryKey key, string name)
        {
            object raw = key.GetValue(name);
            if (raw == null) return new string[0];
            var values = raw as string[] ?? new[] { raw.ToString() };
            return values.Where(v => !string.IsNullOrWhiteSpace(v)).Select(v => v.Trim()).ToArray();
        }

        // Keep the saved static settings available even with the cable unplugged.
        public Snapshot Read()
        {
            var nic = Find();
            var ip = nic.GetIPProperties();
            var state = new Snapshot { Connected = nic.OperationalStatus == OperationalStatus.Up };
            var live = ip.UnicastAddresses.Where(a => a.Address.AddressFamily == AddressFamily.InterNetwork).ToList();
            state.LiveIPs = live.Select(a => a.Address.ToString()).ToArray();
            state.Duplicate = live.Any(a => a.DuplicateAddressDetectionState == DuplicateAddressDetectionState.Duplicate);
            state.PendingAddress = live.Any(a => a.DuplicateAddressDetectionState == DuplicateAddressDetectionState.Tentative
                || a.DuplicateAddressDetectionState == DuplicateAddressDetectionState.Invalid);
            state.LiveDns = ip.DnsAddresses.Where(a => a.AddressFamily == AddressFamily.InterNetwork)
                .Select(a => a.ToString()).ToArray();
            state.LiveGateways = ip.GatewayAddresses.Where(a => a.Address.AddressFamily == AddressFamily.InterNetwork)
                .Select(a => a.Address.ToString()).ToArray();

            var config = state.Settings;
            string path = @"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\" + card.Id.ToString("B");
            using (var key = Registry.LocalMachine.OpenSubKey(path))
            {
                if (key == null) throw new InvalidOperationException("无法读取此网卡的 IPv4 设置。");
                config.Dhcp = Convert.ToInt32(key.GetValue("EnableDHCP", ip.GetIPv4Properties().IsDhcpEnabled ? 1 : 0)) != 0;
                var addresses = Values(key, "IPAddress");
                var masks = Values(key, "SubnetMask");
                for (int i = 0; i < addresses.Length; i++)
                {
                    if (addresses[i] == "0.0.0.0") continue;
                    if (i >= masks.Length) throw new InvalidDataException("网卡的地址与掩码数量不一致。");
                    config.Addresses.Add(new Address { IP = addresses[i], Mask = masks[i] });
                }
                var gateways = Values(key, "DefaultGateway").Where(g => g != "0.0.0.0").ToArray();
                if (gateways.Length > 1 || Values(key, "DefaultGatewayMetric").Any(m => m != "0" && m != "1"))
                    state.Warning = "此网卡包含多个默认网关或自定义网关跃点数，仅支持修改 DNS。";
                config.Gateway = gateways.FirstOrDefault() ?? "";
                config.Dns = string.Join(",", Values(key, "NameServer"))
                    .Split(new[] { ',', ' ', ';', '\t' }, StringSplitOptions.RemoveEmptyEntries).ToList();
            }
            if (live.Any(a => a.PrefixOrigin == PrefixOrigin.Manual &&
                !config.Addresses.Any(entry => entry.IP == a.Address.ToString())))
                state.Warning = "检测到额外的临时 IPv4 地址，仅支持修改 DNS。";
            return state;
        }

        public void Run(string operation, string arguments)
        {
            Find();
            var start = new ProcessStartInfo
            {
                FileName = Path.Combine(Environment.SystemDirectory, "netsh.exe"),
                WorkingDirectory = Environment.SystemDirectory,
                Arguments = "interface ipv4 " + operation + " name=" + card.Index + " " + arguments,
                CreateNoWindow = true, UseShellExecute = false,
                RedirectStandardOutput = true, RedirectStandardError = true
            };
            using (var process = Process.Start(start))
            {
                var output = process.StandardOutput.ReadToEndAsync();
                var error = process.StandardError.ReadToEndAsync();
                if (!process.WaitForExit(20000))
                {
                    process.Kill();
                    process.WaitForExit();
                    throw new TimeoutException(operation + " 超时。");
                }
                string message = (output.Result + " " + error.Result).Trim();
                if (process.ExitCode != 0)
                    throw new InvalidOperationException(operation + " (" + process.ExitCode + ") " + message);
            }
        }
    }

    internal static class Change
    {
        static void WriteIP(INetwork network, Config config)
        {
            if (config.Dhcp)
            {
                network.Run("set address", "source=dhcp");
                return;
            }
            uint gw = config.Gateway == "" ? 0 : IPv4.Parse(config.Gateway, "网关");
            var ordered = config.Addresses.OrderByDescending(row =>
                gw != 0 && ((IPv4.Number(row.IP, "IP") ^ gw) & IPv4.Number(row.Mask, "掩码")) == 0);
            bool first = true;
            foreach (Address row in ordered)
            {
                string args = "address=" + row.IP + " mask=" + row.Mask;
                if (first)
                    network.Run("set address", "source=static " + args + " gateway=" +
                        (config.Gateway == "" ? "none" : config.Gateway));
                else network.Run("add address", args);
                first = false;
            }
        }

        static void WriteDns(INetwork network, Config config)
        {
            if (config.Dns.Count == 0)
            {
                network.Run("set dnsservers", "source=dhcp");
                return;
            }
            network.Run("set dnsservers", "source=static address=" + config.Dns[0] + " validate=no");
            for (int i = 1; i < config.Dns.Count; i++)
                network.Run("add dnsservers", "address=" + config.Dns[i] + " index=" + (i + 1) + " validate=no");
        }

        static void Verify(INetwork network, Config expected, bool ip, bool dns)
        {
            for (int attempt = 0; attempt < 16; attempt++)
            {
                if (attempt > 0) Thread.Sleep(300);
                Snapshot state = network.Read();
                if (dns && !expected.Dns.SequenceEqual(state.Settings.Dns)) continue;
                if (ip && !expected.SameIP(state.Settings)) continue;
                if (ip && !expected.Dhcp && state.Connected)
                {
                    if (state.Duplicate) throw new InvalidOperationException("Windows 检测到 IP 地址冲突。");
                    if (state.PendingAddress || expected.Addresses.Any(a => !state.LiveIPs.Contains(a.IP))) continue;
                }
                return;
            }
            throw new InvalidOperationException("回读的网络设置与目标配置不一致。");
        }

        internal static bool IsAppend(Config before, Config target)
        {
            return !before.Dhcp && before.Gateway == target.Gateway &&
                target.Addresses.Count == before.Addresses.Count + 1 &&
                before.Addresses.Select(a => a.ToString()).SequenceEqual(
                    target.Addresses.Take(before.Addresses.Count).Select(a => a.ToString()));
        }

        public static bool Apply(INetwork network, Config before, Config target, bool dnsOnly,
            Action<Backup> saveBackup)
        {
            before.Validate(dnsOnly);
            target.Validate(dnsOnly);
            var current = network.Read();
            current.Check(dnsOnly);
            if ((!dnsOnly && !current.Settings.SameIP(before)) || !current.Settings.Dns.SequenceEqual(before.Dns))
                throw new InvalidOperationException("确认期间网卡配置已变化，请刷新后重试。");

            bool ip = !dnsOnly && !before.SameIP(target);
            bool dns = !before.Dns.SequenceEqual(target.Dns);
            if (!ip && !dns) return false;
            saveBackup(new Backup { Previous = before, DnsOnly = !ip });
            try
            {
                if (ip)
                {
                    if (IsAppend(before, target))
                    {
                        Address last = target.Addresses.Last();
                        network.Run("add address", "address=" + last.IP + " mask=" + last.Mask);
                    }
                    else WriteIP(network, target);
                }
                if (dns) WriteDns(network, target);
                Verify(network, target, ip, true);
                return true;
            }
            catch (Exception failure)
            {
                var errors = new List<string>();
                if (ip)
                {
                    try { WriteIP(network, before); }
                    catch (Exception e) { errors.Add(e.Message); }
                }
                try
                {
                    if (!network.Read().Settings.Dns.SequenceEqual(before.Dns))
                        WriteDns(network, before);
                }
                catch (Exception e) { errors.Add(e.Message); }
                try { Verify(network, before, ip, true); }
                catch (Exception e) { errors.Add(e.Message); }
                string result = errors.Count == 0 ? "已恢复原配置。" :
                    "恢复遇到问题，请检查网卡并使用「恢复上次」。\n" + string.Join("\n", errors);
                throw new InvalidOperationException("应用失败：" + failure.Message + "\n" + result, failure);
            }
        }
    }
}
