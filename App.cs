using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;

[assembly: AssemblyTitle("QuickIP")]
[assembly: AssemblyProduct("QuickIP")]
[assembly: AssemblyDescription("QuickIP 网络配置工具")]
[assembly: AssemblyVersion("1.1.0.0")]

namespace QuickIP
{
    internal static class Program
    {
        [STAThread]
        public static void Main(string[] args)
        {
            bool first;
            bool background = args.Contains("--tray");
            const string name = @"Local\QuickIP.7CE124D8-E1A4-4FA2-9620-DD49F2DC2D1A";
            using (var mutex = new Mutex(true, name, out first))
            using (var wake = new EventWaitHandle(false, EventResetMode.AutoReset, name + ".show"))
            {
                if (!first)
                {
                    if (!background) wake.Set();
                    return;
                }
                try
                {
                    var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
                    var store = Storage.Open(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData));
                    var editor = new Editor(store);
                    app.MainWindow = editor.Window;
                    using (var tray = new Tray(editor))
                    {
                        var listener = ThreadPool.RegisterWaitForSingleObject(wake, delegate
                        {
                            app.Dispatcher.BeginInvoke(new Action(editor.ShowMain));
                        }, null, Timeout.Infinite, false);
                        try
                        {
                            if (!background) editor.ShowMain();
                            app.Run();
                        }
                        finally { listener.Unregister(null); }
                    }
                }
                catch (Exception e)
                {
                    MessageBox.Show(e.GetBaseException().Message, "QuickIP 启动或运行出错",
                        MessageBoxButton.OK, MessageBoxImage.Error);
                }
            }
        }
    }

    public sealed class Tile
    {
        public string Title { get; set; }
        public string Detail { get; set; }
        public Config Profile { get; set; }
    }

    internal sealed partial class Editor
    {
        const string ProfileFile = "profiles.json";
        readonly Storage store;
        public readonly Window Window;
        readonly ComboBox cards;
        readonly ListBox profiles;
        readonly StackPanel rows;
        readonly TextBox profileName;
        readonly TextBlock status;
        readonly Config automatic = new Config { Dhcp = true };
        List<Config> saved = new List<Config>();
        Snapshot actual;
        INetwork network;
        internal bool Busy { get { return busy; } }
        internal Adapter SelectedCard { get { return Card; } }
        internal Snapshot Current { get { return actual; } }
        internal IEnumerable<Config> Profiles { get { return saved; } }
        internal event Action Updated;
        internal event Action<string, bool> Result;
        internal event Action Idle;
        Guid wanted;
        string loadedText;
        bool busy;
        bool loading;
        bool canSave = true;

        T Get<T>(string name) where T : FrameworkElement { return (T)Window.FindName(name); }
        Button Button(string name) { return Get<Button>(name); }
        RadioButton Radio(string name) { return Get<RadioButton>(name); }
        TextBox Box(string name) { return Get<TextBox>(name); }
        Adapter Card { get { return cards.SelectedItem as Adapter; } }
        string BackupFile { get { return "previous-" + Card.Id.ToString("N") + ".json"; } }

        public Editor(Storage storage)
        {
            store = storage;
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("Main.xaml"))
                Window = (Window)XamlReader.Load(stream);
            Window.MaxHeight = SystemParameters.WorkArea.Height;
            Window.Height = Math.Min(Window.Height, Window.MaxHeight);
            Window.Width = Math.Min(Window.Width, SystemParameters.WorkArea.Width);
            cards = Get<ComboBox>("Cards");
            profiles = Get<ListBox>("Profiles");
            rows = Get<StackPanel>("Rows");
            profileName = Box("ProfileName");
            status = Get<TextBlock>("Status");
            SetupSettings();
            SetupQuick();
            profileName.TextChanged += delegate { Show("Hint", profileName.Text.Length == 0); };
            foreach (string name in new[] { "AutoIP", "StaticIP", "AutoDns", "StaticDns" })
                Radio(name).Checked += delegate { UpdateModes(); };
            cards.SelectionChanged += delegate { if (!loading) SelectCard(); };
            profiles.SelectionChanged += delegate
            {
                if (!loading && profiles.SelectedItem != null) LoadProfile(((Tile)profiles.SelectedItem).Profile);
            };
            Button("Refresh").Click += delegate { RefreshCards(); };
            Button("New").Click += delegate
            {
                profiles.SelectedIndex = -1;
                LoadProfile(new Config());
                profileName.Focus();
            };
            Button("Save").Click += delegate { Save(); };
            Button("Delete").Click += delegate { Delete(); };
            Button("Add").Click += delegate
            {
                var input = AddRow(new Address { IP = "", Mask = "255.255.255.0" });
                input.Focus();
                input.BringIntoView();
            };
            Button("Apply").Click += delegate { Apply(false, false); };
            Button("OnlyDns").Click += delegate { Apply(true, false); };
            Button("Restore").Click += delegate { Apply(false, true); };

            try
            {
                var data = store.Read<List<Config>>(ProfileFile) ?? new List<Config>();
                foreach (var entry in data)
                {
                    if (entry == null || string.IsNullOrWhiteSpace(entry.Name))
                        throw new InvalidDataException("方案名称缺失。");
                    entry.Validate(false);
                }
                saved = data;
            }
            catch (Exception e)
            {
                canSave = false;
                Button("Save").IsEnabled = false;
                Error("方案文件读取失败，已暂停保存以保护原文件。\n" + e.Message);
            }
            RefreshCards();
        }

        void Show(string name, bool visible)
        {
            Get<FrameworkElement>(name).Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        }

        void Report(string text, bool problem = false)
        {
            status.Text = text;
            status.ToolTip = text;
            status.SetResourceReference(TextBlock.ForegroundProperty, problem ? "Danger" : "Secondary");
        }

        void Error(string text)
        {
            if (Window.IsVisible) MessageBox.Show(Window, text, "QuickIP", MessageBoxButton.OK, MessageBoxImage.Warning);
            else MessageBox.Show(text, "QuickIP", MessageBoxButton.OK, MessageBoxImage.Warning);
        }

        bool Confirm(string title, string text)
        {
            var owner = Quick != null && Quick.IsVisible ? Quick : Window;
            return MessageBox.Show(owner, text, title, MessageBoxButton.OKCancel,
                MessageBoxImage.Question, MessageBoxResult.Cancel) == MessageBoxResult.OK;
        }

        internal static Adapter Resolve(IEnumerable<Adapter> list, Guid id)
        {
            return id == Guid.Empty ? list.FirstOrDefault() : list.FirstOrDefault(a => a.Id == id);
        }

        internal void RefreshCards(bool passive = false)
        {
            if (busy || cards.IsDropDownOpen || QuickGet<ComboBox>("QuickCards").IsDropDownOpen) return;
            loading = true;
            string error = null;
            try
            {
                var list = Adapter.All();
                cards.ItemsSource = list;
                cards.SelectedItem = Resolve(list, wanted);
            }
            catch (Exception e)
            {
                cards.ItemsSource = null;
                error = e.Message;
            }
            finally { loading = false; }
            SelectCard(passive);
            if (error != null) Report("无法列出网卡：" + error, true);
        }

        void SelectCard(bool passive = false)
        {
            if (Card != null && Card.Id != wanted)
            {
                wanted = Card.Id;
                if (Options.Remember) SaveSettings();
            }
            network = Card == null ? null : new WindowsNetwork(Card);
            cards.ToolTip = Card == null ? null : Card.ToString();
            ReadCurrent();
            RefreshList(null, passive);
        }

        void Changed()
        {
            RefreshQuick();
            if (Updated != null) Updated();
        }

        void ReadCurrent()
        {
            actual = null;
            try
            {
                if (network != null) actual = network.Read();
                if (actual == null) Report(wanted == Guid.Empty ? "未找到 IPv4 网卡" : "原网卡已移除，请重新选择", true);
                else Report("选择方案后可预览和编辑");
                if (actual != null && actual.Warning != "") Report(actual.Warning, true);
            }
            catch (Exception e) { Report("读取失败：" + e.Message, true); }
            bool ready = actual != null;
            bool connected = ready && actual.Connected;
            Button("Apply").IsEnabled = ready && actual.Warning == "";
            Button("OnlyDns").IsEnabled = ready;
            Button("Restore").IsEnabled = ready;
            Get<Border>("Connection").SetResourceReference(Border.BackgroundProperty, connected ? "OnlineFill" : "PanelFill");
            var link = Get<TextBlock>("LinkState");
            link.SetResourceReference(TextBlock.ForegroundProperty, connected ? "Online" : "Muted");
            link.Text = !ready ? "不可用" : connected ? "●  已连接" : "○  未连接";
            var info = Get<TextBlock>("Actual");
            Get<TextBlock>("ActualTitle").Text = !ready ? "当前网卡" :
                actual.Settings.Dhcp ? "当前网卡  ·  DHCP" : "当前网卡  ·  手动";
            if (!ready) { info.Text = "暂无配置"; return; }
            var c = actual.Settings;
            var ips = Addresses(actual);
            var dns = c.Dns.Count == 0 ? actual.LiveDns : c.Dns.ToArray();
            var gw = c.Dhcp ? actual.LiveGateways.FirstOrDefault() : c.Gateway;
            info.Text = (ips.Length == 0 ? "暂无地址" : string.Join("\n", ips)) +
                "\n网关   " + (string.IsNullOrEmpty(gw) ? "—" : gw) +
                "\nDNS   " + (dns.Length == 0 ? "自动" : string.Join("\n          ", dns));
        }

        string EditorText()
        {
            var fields = new List<string> { profileName.Text, Box("Gateway").Text, Box("Dns").Text,
                Radio("AutoIP").IsChecked.ToString(), Radio("AutoDns").IsChecked.ToString() };
            foreach (Grid row in rows.Children)
            {
                fields.Add(((TextBox)row.Children[0]).Text);
                fields.Add(((TextBox)row.Children[1]).Text);
            }
            return string.Join("\n", fields);
        }

        void RefreshList(Config select, bool passive = false)
        {
            var previous = profiles.SelectedItem as Tile;
            bool preserve = passive && loadedText != null &&
                (loadedText != EditorText() || previous == null || saved.Contains(previous.Profile) ||
                previous.Profile == automatic);
            if (preserve && previous != null) select = previous.Profile;
            var items = new List<Tile>();
            if (actual != null)
                items.Add(new Tile { Title = "当前配置", Detail = Card.Name, Profile = actual.Settings });
            items.Add(new Tile { Title = "自动获取", Detail = "DHCP  ·  自动 DNS", Profile = automatic });
            foreach (var item in saved)
            {
                string detail = item.Dhcp ? "DHCP" : item.Addresses[0].ToString();
                if (item.Addresses.Count > 1) detail += "  +" + (item.Addresses.Count - 1);
                items.Add(new Tile { Title = item.Name, Detail = detail, Profile = item });
            }
            loading = true;
            profiles.ItemsSource = items;
            profiles.SelectedItem = items.FirstOrDefault(i => i.Profile == select) ?? items.First();
            if (preserve && previous == null) profiles.SelectedIndex = -1;
            loading = false;
            if (!preserve)
            {
                profiles.ScrollIntoView(profiles.SelectedItem);
                LoadProfile(((Tile)profiles.SelectedItem).Profile);
            }
            Changed();
        }

        void LoadProfile(Config profile)
        {
            profileName.Text = profile.Name;
            Show("Delete", saved.Contains(profile));
            rows.Children.Clear();
            foreach (var address in profile.Addresses) AddRow(address);
            if (rows.Children.Count == 0) AddRow(new Address { IP = "", Mask = "255.255.255.0" });
            Box("Gateway").Text = profile.Gateway;
            Box("Dns").Text = string.Join(", ", profile.Dns);
            Radio(profile.Dhcp ? "AutoIP" : "StaticIP").IsChecked = true;
            Radio(profile.Dns.Count == 0 ? "AutoDns" : "StaticDns").IsChecked = true;
            UpdateModes();
            Get<ScrollViewer>("EditorScroll").ScrollToTop();
            loadedText = EditorText();
        }

        void UpdateModes()
        {
            bool manual = Radio("StaticIP").IsChecked == true;
            Show("StaticFields", manual);
            Show("DhcpHint", !manual);
            Show("DnsFields", Radio("StaticDns").IsChecked == true);
        }

        TextBox AddRow(Address value)
        {
            var row = new Grid { Margin = new Thickness(0, 0, 0, 8) };
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(38) });
            var ip = new TextBox { Text = value.IP, Margin = new Thickness(0, 0, 10, 0), MaxLength = 15 };
            var mask = new TextBox { Text = value.Mask, Margin = new Thickness(0, 0, 8, 0), MaxLength = 15 };
            var remove = new Button { Content = "−", Padding = new Thickness(0), FontSize = 18, ToolTip = "移除此地址" };
            remove.Click += delegate
            {
                if (rows.Children.Count > 1) rows.Children.Remove(row);
                else { ip.Clear(); mask.Text = "255.255.255.0"; ip.Focus(); }
            };
            Grid.SetColumn(mask, 1);
            Grid.SetColumn(remove, 2);
            row.Children.Add(ip);
            row.Children.Add(mask);
            row.Children.Add(remove);
            rows.Children.Add(row);
            return ip;
        }

        internal Config Draft(bool dnsOnly)
        {
            var value = new Config { Name = profileName.Text.Trim(), Dhcp = Radio("AutoIP").IsChecked == true };
            if (!dnsOnly && !value.Dhcp)
            {
                foreach (Grid row in rows.Children)
                    value.Addresses.Add(new Address { IP = ((TextBox)row.Children[0]).Text.Trim(),
                        Mask = ((TextBox)row.Children[1]).Text.Trim() });
                value.Gateway = Box("Gateway").Text.Trim();
            }
            if (Radio("StaticDns").IsChecked == true)
            {
                value.Dns = Box("Dns").Text.Split(new[] { ',', '，', ' ', ';', '；', '\t' },
                    StringSplitOptions.RemoveEmptyEntries).ToList();
                if (value.Dns.Count == 0) throw new FormatException("请输入 DNS 服务器地址。");
            }
            value.Validate(dnsOnly);
            return value;
        }

        void Save()
        {
            if (!canSave) return;
            try
            {
                var profile = Draft(false);
                if (profile.Name == "") { profileName.Focus(); throw new FormatException("请先填写方案名称。"); }
                var updated = new List<Config>(saved);
                int index = updated.FindIndex(x => string.Equals(x.Name, profile.Name, StringComparison.OrdinalIgnoreCase));
                if (index < 0) updated.Add(profile);
                else
                {
                    if (!Confirm("保存方案", "覆盖已有方案「" + profile.Name + "」？")) return;
                    updated[index] = profile;
                }
                store.Write(ProfileFile, updated);
                saved = updated;
                RefreshList(profile);
                Report("方案已保存");
            }
            catch (Exception e) { Error(e.Message); }
        }

        void Delete()
        {
            var item = profiles.SelectedItem as Tile;
            if (item == null || !saved.Contains(item.Profile) || !canSave) return;
            if (!Confirm("删除方案", "删除方案「" + item.Title + "」？")) return;
            try
            {
                var updated = new List<Config>(saved);
                updated.Remove(item.Profile);
                store.Write(ProfileFile, updated);
                saved = updated;
                RefreshList(null);
                Report("方案已删除");
            }
            catch (Exception e) { Error(e.Message); }
        }

        internal async void Apply(bool dnsOnly, bool restore, Config preset = null, bool quick = false)
        {
            if (busy || actual == null) return;
            busy = true;
            bool started = false;
            try
            {
                var selectedNetwork = network;
                string file = BackupFile;
                Config target;
                if (restore)
                {
                    var backup = store.Read<Backup>(file);
                    if (backup == null || backup.Previous == null) throw new InvalidDataException("此网卡暂无可恢复的配置。");
                    dnsOnly = backup.DnsOnly;
                    target = backup.Previous;
                }
                else target = preset ?? Draft(dnsOnly);
                target.Validate(dnsOnly);
                actual.Check(dnsOnly);
                Config before = actual.Settings;
                bool changeIP = !dnsOnly && !before.SameIP(target);
                if (!changeIP && before.Dns.SequenceEqual(target.Dns))
                {
                    Report("配置已相同");
                    if (quick) Quick.Hide();
                    return;
                }
                string title = restore ? "恢复上次配置" : changeIP ? "应用网络配置" : "仅应用 DNS";
                string summary = Card.Name + "\n" + Card.Model + "\n\n" + target.Describe(!changeIP);
                if (!changeIP) summary += "\n\n将更新此网卡的 IPv4 DNS。";
                else if (Change.IsAppend(before, target))
                    summary += "\n\n将追加 " + target.Addresses.Last() + "，保留已有地址和网关。";
                else summary += "\n\n将替换该网卡的 IPv4 地址和默认网关，连接可能中断。";
                if (before.Dhcp && !target.Dhcp && changeIP) summary += "\n此操作将关闭 DHCP。";
                if (Options.AskBefore && !Confirm(title, summary)) return;
                if (network != selectedNetwork) throw new InvalidOperationException("目标网卡已变化，请重新确认。");

                started = true;
                Get<Grid>("Root").IsEnabled = false;
                QuickGet<StackPanel>("QuickRoot").IsEnabled = false;
                QuickMessage("正在应用并回读配置…", false);
                Report("正在应用并回读配置…");
                await Task.Run(() => Change.Apply(selectedNetwork, before, target, dnsOnly, b => store.Write(file, b)));
                ReadCurrent();
                RefreshList(null, quick);
                if (actual == null) throw new InvalidOperationException(status.Text);
                string result = actual.Connected ? "已应用并回读配置" : "已保存设置，网卡未连接";
                Report(result);
                QuickMessage("");
                Quick.Hide();
                if (Result != null) Result(Card.Name + " · " + result, true);
            }
            catch (Exception e)
            {
                if (started)
                {
                    ReadCurrent();
                    RefreshList(null, true);
                }
                Report("应用失败，请检查配置", true);
                if (quick)
                {
                    QuickMessage(e.Message);
                    if (!Quick.IsVisible) ShowQuick(false);
                }
                else Error(e.Message);
                if (started && Result != null) Result(e.Message, false);
            }
            finally
            {
                busy = false;
                Get<Grid>("Root").IsEnabled = true;
                QuickGet<StackPanel>("QuickRoot").IsEnabled = true;
                if (Idle != null) Idle();
            }
        }
    }
}
