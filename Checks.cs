using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Runtime.InteropServices;
using System.Windows.Interop;
using System.Threading.Tasks;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace QuickIP
{
    internal sealed class FakeNetwork : INetwork
    {
        public Config Current;
        public int FailAt;
        public bool Conflict;
        public readonly List<string> Commands = new List<string>();
        public Snapshot Read()
        {
            return new Snapshot { Settings = Current, Connected = Conflict, Duplicate = Conflict && !Current.Dhcp };
        }

        public void Run(string operation, string arguments)
        {
            Commands.Add(operation + " " + arguments);
            if (Commands.Count == FailAt) throw new IOException("simulated");
            var args = arguments.Split(' ').Select(s => s.Split('=')).ToDictionary(pair => pair[0], pair => pair[1]);
            bool dhcp = args.ContainsKey("source") && args["source"] == "dhcp";
            if (operation == "set address")
            {
                Current = new Config { Dhcp = dhcp, Dns = new List<string>(Current.Dns) };
                if (dhcp) return;
                Current.Gateway = args["gateway"] == "none" ? "" : args["gateway"];
            }
            if (operation.EndsWith("dnsservers"))
            {
                if (operation == "set dnsservers") Current.Dns = new List<string>();
                if (!dhcp) Current.Dns.Add(args["address"]);
            }
            else Current.Addresses.Add(new Address { IP = args["address"], Mask = args["mask"] });
        }
    }

    internal static class Checks
    {
        static int checks;
        static void Check(bool ok, string name)
        {
            if (!ok) throw new Exception("FAIL: " + name);
            checks++;
        }

        static Config Sample()
        {
            return new Config { Name = "产线 A · PLC 和相机",
                Addresses = new List<Address> {
                    new Address { IP = "192.168.10.100", Mask = "255.255.255.0" },
                    new Address { IP = "192.168.20.100", Mask = "/24" }
                }, Dns = new List<string> { "192.168.10.1", "192.168.20.1" }
            };
        }

        static void Invalid(Action<Config> breakField)
        {
            Config c = Sample();
            breakField(c);
            try { c.Validate(false); }
            catch (FormatException) { checks++; return; }
            throw new Exception("Accepted invalid configuration");
        }

        static void CheckChanges()
        {
            Invalid(c => c.Addresses[0].IP = "01.2.3.4");
            Invalid(c => c.Addresses[0].IP = "192.168.10.255");
            Invalid(c => c.Addresses[0].IP = c.Addresses[1].IP);
            Invalid(c => c.Addresses[0].Mask = "255.0.255.0");
            Invalid(c => c.Addresses[0].Mask = "/33");
            Invalid(c => c.Dns.Add("8.8.8.8 & whoami"));
            Invalid(c => c.Dns.Add("8.8.8.256"));
            Invalid(c => c.Gateway = "192.168.10.100");
            Invalid(c => c.Gateway = "192.168.30.1");
            Invalid(c => c.Dhcp = true);
            for (int n = 1; n <= 32; n++)
                Check(IPv4.Prefix(IPv4.NormalizeMask("/" + n)) == n, "mask " + n);

            var original = new Config { Dhcp = true };
            var target = Sample();
            var net = new FakeNetwork { Current = original };
            Backup backup = null;
            Change.Apply(net, original, target, false, b => backup = b);
            Check(backup.Previous.Dhcp && !backup.DnsOnly, "backup");
            Check(net.Current.SameIP(target) && net.Current.Dns.SequenceEqual(target.Dns), "multi IP and DNS");
            Check(net.Commands[0].EndsWith("gateway=none") && net.Commands[1].StartsWith("add address "), "offline");
            Check(!Change.Apply(net, target, target, false, b => { throw new Exception(); }), "no-op");
            var current = Sample();
            current.Validate(false);
            Change.Apply(net, current, original, true, b => backup = b);
            Check(net.Current.SameIP(target) && backup.DnsOnly && net.Current.Dns.Count == 0, "DNS only");
            Check(net.Commands.Count == 5 && net.Commands.Last() == "set dnsservers source=dhcp", "DNS reset");
            Change.Apply(net, net.Current, original, false, b => backup = b);
            Check(net.Current.Dhcp && net.Current.Addresses.Count == 0, "DHCP reset");
            for (int i = 1; i <= 4; i++)
            {
                net = new FakeNetwork { Current = new Config { Dhcp = true }, FailAt = i };
                try { Change.Apply(net, original, target, false, b => backup = b); throw new Exception("failure ignored"); }
                catch (InvalidOperationException e)
                {
                    Check(e.InnerException is IOException && net.Current.Dhcp && net.Current.Dns.Count == 0, "rollback " + i);
                }
            }
            net = new FakeNetwork { Current = original };
            target.Gateway = "192.168.20.1";
            Change.Apply(net, original, target, false, b => backup = b);
            Check(net.Commands[0].Contains("address=192.168.20.100"), "gateway subnet");
            try { Change.Apply(net, original, target, false, b => backup = b); throw new Exception("stale state"); }
            catch (InvalidOperationException) { Check(net.Commands.Count == 4, "stale state blocked"); }
            net = new FakeNetwork { Current = original };
            try { Change.Apply(net, original, target, false, b => { throw new IOException(); }); }
            catch (IOException) { Check(net.Commands.Count == 0, "backup failure"); }
            net = new FakeNetwork { Current = original, Conflict = true };
            try { Change.Apply(net, original, target, false, b => backup = b); throw new Exception("missed conflict"); }
            catch (InvalidOperationException e)
            {
                Check(e.Message.Contains("冲突") && net.Current.Dhcp && net.Current.Dns.Count == 0, "conflict rollback");
            }
            var multi = Sample();
            multi.Validate(false);
            net = new FakeNetwork { Current = Sample(), FailAt = 2 };
            try { Change.Apply(net, multi, original, false, b => backup = b); throw new Exception("missed failure"); }
            catch (InvalidOperationException)
            {
                Check(net.Current.SameIP(multi) && net.Current.Dns.SequenceEqual(multi.Dns), "restore multiple IPs");
            }
            net = new FakeNetwork { Current = Sample(), FailAt = 2 };
            var dns = new Config { Dns = new List<string> { "10.1.0.1", "10.1.0.2" } };
            try { Change.Apply(net, multi, dns, true, b => backup = b); throw new Exception("missed DNS failure"); }
            catch (InvalidOperationException)
            {
                Check(net.Current.Dns.SequenceEqual(multi.Dns) && net.Commands.All(c => c.Contains("dnsservers")),
                    "DNS rollback without touching IPs");
            }
        }

        static void CheckShortcuts()
        {
            var original = Sample();
            original.Gateway = "192.168.10.1";
            original.Validate(false);
            var append = Editor.MakeTemporary(original, "10.0.0.9", "/24", true);
            Check(append.Addresses.Count == 3 && original.Addresses.Count == 2, "append without changing backup");
            Check(append.Gateway == original.Gateway && append.Dns.SequenceEqual(original.Dns), "retain routing and DNS");
            var fake = new FakeNetwork { Current = Sample() };
            fake.Current.Gateway = original.Gateway;
            fake.Current.Validate(false);
            Backup snapshot = null;
            Change.Apply(fake, original, append, false, b => snapshot = b);
            Check(fake.Commands.Count == 1 && fake.Commands[0].StartsWith("add address"), "add without clearing existing addresses");
            Check(snapshot.Previous.Addresses.Count == 2 && !snapshot.DnsOnly, "temporary backup");
            Change.Apply(fake, append, snapshot.Previous, false, b => snapshot = b);
            Check(fake.Current.SameIP(original), "undo append");
            var replace = Editor.MakeTemporary(original, "10.0.0.9", "/24", false);
            Check(replace.Addresses.Count == 1 && replace.Gateway == "" && replace.Dns.SequenceEqual(original.Dns), "replace");
            var auto = new Config { Dhcp = true };
            try { Editor.MakeTemporary(auto, "10.0.0.9", "/24", true); throw new Exception("DHCP append"); }
            catch (InvalidOperationException e) { Check(e.Message.Contains("DHCP"), "DHCP warning"); }
            var card = new Adapter { Name = "USB", Id = Guid.NewGuid() };
            Check(Editor.Resolve(new[] { card }, Guid.NewGuid()) == null, "never fall back on unplug");
            Check(Editor.Resolve(new[] { new Adapter(), card }, card.Id) == card, "restore adapter by GUID");
            var state = new Snapshot { Settings = original, Connected = true };
            var colors = new HashSet<string> { Tray.IconColor(state, false), Tray.IconColor(state, true) };
            Check(Tray.Tooltip(card, state).Contains("192.168.20.100/24") && Tray.Tooltip(card, state).Contains("DNS"), "tooltip");
            state.Settings = auto;
            colors.Add(Tray.IconColor(state, false));
            state.Connected = false;
            colors.Add(Tray.IconColor(state, false));
            Check(colors.Count == 4, "icon states");
            Check(Editor.Matches(auto, state) && !Editor.Matches(original, state), "active profile");
        }

        static void Render(FrameworkElement content, string filename)
        {
            content.UpdateLayout();
            var bmp = new RenderTargetBitmap((int)Math.Ceiling(content.RenderSize.Width + content.Margin.Left + content.Margin.Right),
                (int)Math.Ceiling(content.RenderSize.Height + content.Margin.Top + content.Margin.Bottom), 96, 96, PixelFormats.Pbgra32);
            bmp.Render(content);
            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(bmp));
            using (var file = File.Create(filename)) encoder.Save(file);
        }

        static void Click(Window window, string name)
        {
            ((Button)window.FindName(name)).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        }

        static void CheckWindow(Storage storage, string preview)
        {
            var editor = new Editor(storage);
            var window = editor.Window;
            var list = (ListBox)window.FindName("Profiles");
            Check(editor.Options.Theme == "System" && editor.Options.Notify && editor.Options.AskBefore &&
                editor.Options.Remember, "preference defaults");
            editor.SetTheme("Light");
            var surface = (Border)editor.Quick.FindName("Shell");
            var light = surface.Background;
            editor.SetTheme("Dark");
            Check(light != null && surface.Background != light && editor.Dark, "live panel theme");
            Check(storage.Read<Preferences>("settings.json").Theme == "Dark", "theme saved");
            Click(window, "New");
            ((TextBox)window.FindName("ProfileName")).Text = "产线 A · PLC 和相机";
            var rows = (StackPanel)window.FindName("Rows");
            Click(window, "Add");
            for (int i = 0; i < 2; i++)
                ((TextBox)((Grid)rows.Children[i]).Children[0]).Text = Sample().Addresses[i].IP;
            ((RadioButton)window.FindName("StaticDns")).IsChecked = true;
            ((TextBox)window.FindName("Dns")).Text = "192.168.10.1，192.168.20.1";
            editor.RefreshCards(true);
            Check(((TextBox)window.FindName("ProfileName")).Text == "产线 A · PLC 和相机", "preserve drafts on refresh");
            var profile = Sample();
            profile.Validate(false);
            Check(editor.Draft(false).SameIP(profile), "editor");
            Check(editor.Draft(true).Dns.SequenceEqual(profile.Dns), "DNS editor");
            Click(window, "Save");
            Check(storage.Read<List<Config>>("profiles.json")[0].SameIP(profile), "save");
            Check(((Tile)list.SelectedItem).Title == profile.Name, "saved tile");
            var root = (Grid)window.FindName("Root");
            var small = new Size(764, 496);
            root.Measure(small);
            root.Arrange(new Rect(small));
            root.UpdateLayout();
            var scroll = (ScrollViewer)window.FindName("EditorScroll");
            Check(scroll.ScrollableHeight > 0 && scroll.ScrollableWidth == 0, "small screen scrolling");
            Check(((Button)window.FindName("Apply")).ActualWidth >= 90, "apply accessible");
            var size = new Size(930, 665);
            root.Measure(size);
            root.Arrange(new Rect(size));
            root.UpdateLayout();
            Check(scroll.ScrollableHeight == 0, "two address layout");
            var panelSize = new Size(378, double.PositiveInfinity);
            surface.Measure(panelSize);
            surface.Arrange(new Rect(0, 0, 378, surface.DesiredSize.Height));
            surface.UpdateLayout();
            Check(surface.ActualHeight > 300 && surface.ActualWidth == 354, "compact panel layout");
            Check(((StackPanel)editor.Quick.FindName("QuickProfiles")).Children.Count == 2, "saved profiles and DHCP");
            if (preview != null)
            {
                // Use illustrative details in the exported preview, never the host's addresses.
                ((TextBlock)window.FindName("ActualTitle")).Text = "当前网卡  ·  DHCP";
                ((TextBlock)window.FindName("Actual")).Text = "192.168.1.25\n网关   192.168.1.1\nDNS   192.168.1.1";
                var items = (List<Tile>)list.ItemsSource;
                items[0].Detail = "以太网";
                list.Items.Refresh();
                var title = ((ComboBox)window.FindName("Cards")).Template.FindName("PART_Popup", (ComboBox)window.FindName("Cards"));
                Check(title != null, "adapter menu");
                var combo = (ComboBox)window.FindName("Cards");
                var templateGrid = (Grid)VisualTreeHelper.GetChild(combo, 0);
                ((TextBlock)templateGrid.Children[1]).Text = "以太网   ·   USB Gigabit Ethernet";
                Render(root, preview);
                editor.SetTheme("Light");
                Render(root, preview + ".light.png");
                editor.SetTheme("Dark");
                var quick = editor.Quick;
                ((TextBlock)quick.FindName("QuickState")).Text = "●  已连接";
                ((TextBlock)quick.FindName("QuickAddresses")).Text = "192.168.10.100/24\n192.168.20.100/24";
                ((TextBlock)quick.FindName("QuickMode")).Text = "静态";
                var quickCombo = (ComboBox)quick.FindName("QuickCards");
                var quickGrid = (Grid)VisualTreeHelper.GetChild(quickCombo, 0);
                ((TextBlock)quickGrid.Children[1]).Text = "以太网   ·   USB Gigabit Ethernet";
                surface.UpdateLayout();
                surface.InvalidateMeasure();
                surface.Measure(panelSize);
                surface.Arrange(new Rect(0, 0, 378, surface.DesiredSize.Height));
                surface.UpdateLayout();
                Render(surface, preview + ".tray.png");
            }
            var remove = (Button)((Grid)rows.Children[1]).Children[2];
            remove.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Check(editor.Draft(false).Addresses.Count == 1, "remove IP");
            ((RadioButton)window.FindName("AutoIP")).IsChecked = true;
            Check(editor.Draft(false).Dhcp && editor.Draft(false).Addresses.Count == 0, "DHCP toggle");
            editor.Quick.Close();
            window.Close();
        }

        [DllImport("user32.dll")]
        static extern IntPtr SendMessage(IntPtr window, int msg, IntPtr id, IntPtr action);

        static void Desktop(Storage storage)
        {
            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
            var editor = new Editor(storage);
            Exception error = null;
            using (var tray = new Tray(editor))
            {
                app.Startup += async delegate
                {
                    try
                    {
                        var window = editor.Window;
                        var handle = new WindowInteropHelper(window).Handle;
                        Check(!window.IsVisible, "tray registration and background startup");
                        editor.ShowMain();
                        Click(window, "New");
                        ((TextBox)window.FindName("ProfileName")).Text = "draft";
                        window.Close();
                        Check(!window.IsVisible, "close hides window");
                        SendMessage(handle, 0x8000 + 41, (IntPtr)1, (IntPtr)0x202);
                        await Task.Delay(System.Windows.Forms.SystemInformation.DoubleClickTime + 250);
                        Check(editor.Quick.IsVisible, "tray click opens panel");
                        SendMessage(handle, 0x8000 + 41, (IntPtr)1, (IntPtr)0x203);
                        SendMessage(handle, 0x8000 + 41, (IntPtr)1, (IntPtr)0x202);
                        Check(window.IsVisible && !editor.Quick.IsVisible, "double click restores editor");
                        Check(((TextBox)window.FindName("ProfileName")).Text == "draft", "draft preserved");
                        Click(window, "Settings");
                        Check(((Grid)window.FindName("Preferences")).IsVisible, "settings open");
                        var start = (CheckBox)window.FindName("StartAtLogin");
                        Check(start.IsEnabled, "Task Scheduler read: " + start.ToolTip);
                        dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service", true));
                        service.Connect();
                        dynamic definition = LoginTask.Definition(service);
                        Check(definition.Actions[1].Arguments == "--tray" && definition.Triggers[1].Type == 9 &&
                            definition.Principal.RunLevel == 1 && definition.Settings.ExecutionTimeLimit == "PT0S",
                            "logon task definition, in memory only");
                        Click(window, "CloseSettings");
                        window.WindowState = WindowState.Minimized;
                        await Task.Delay(200);
                        Check(!window.IsVisible, "minimize hides to tray");
                        SendMessage(handle, 0x8000 + 41, (IntPtr)1, (IntPtr)0x205);
                        await Task.Delay(100);
                        Check(tray.Menu != null && tray.Menu.Visible, "tray context menu");
                        var exit = tray.Menu.Items.Cast<System.Windows.Forms.ToolStripItem>().Single(i => i.Text == "退出");
                        exit.PerformClick();
                        await Task.Delay(900);
                        throw new Exception("Exit menu did not stop the application");
                    }
                    catch (Exception e) { error = e; tray.RequestExit(); }
                };
                app.Run();
            }
            if (error != null) throw error;
            Check(!editor.Window.IsVisible && !editor.Quick.IsVisible, "explicit exit");
        }

        static void CheckImport(string root)
        {
            string legacy = Path.Combine(root, Storage.LegacyFolder);
            string current = Path.Combine(root, "QuickIP");
            var old = new Storage(legacy);
            string backup = "previous-" + Guid.NewGuid().ToString("N") + ".json";
            try
            {
                old.Write("profiles.json", new List<Config> { Sample() });
                old.Write("settings.json", new Preferences { Theme = "Dark" });
                old.Write(backup, new Backup { Previous = Sample(), DnsOnly = true });
                old.Write("previous-other.json", new Config());
                var imported = Storage.Open(root);
                Check(imported.Read<List<Config>>("profiles.json").Single().Name == Sample().Name, "profile import");
                Check(imported.Read<Preferences>("settings.json").Theme == "Dark", "settings import");
                Check(imported.Read<Backup>(backup).DnsOnly, "per-adapter backup import");
                Check(!File.Exists(Path.Combine(current, "previous-other.json")), "skip unrelated files");
                imported.Write("settings.json", new Preferences { Theme = "Light" });
                Check(Storage.Open(root).Read<Preferences>("settings.json").Theme == "Light", "respect current data");
                Check(old.Read<Preferences>("settings.json").Theme == "Dark", "preserve source");
            }
            finally
            {
                foreach (string directory in new[] { current, legacy })
                {
                    if (!Directory.Exists(directory)) continue;
                    foreach (string file in Directory.EnumerateFiles(directory)) File.Delete(file);
                    Directory.Delete(directory);
                }
            }
        }

        [STAThread]
        static int Main(string[] args)
        {
            try
            {
                CheckChanges();
                CheckShortcuts();
                int read = 0;
                foreach (Adapter card in Adapter.All())
                {
                    var state = new WindowsNetwork(card).Read();
                    Console.WriteLine("Adapter #{0}: up={1} DHCP={2} static={3} DNS={4} guarded={5}",
                        card.Index, state.Connected, state.Settings.Dhcp, state.Settings.Addresses.Count,
                        state.Settings.Dns.Count, state.Warning != "");
                    read++;
                }
                Console.WriteLine("Read {0} real adapters, simulated writes only.", read);
                string path = Path.Combine(Path.GetTempPath(), "QuickIP-check-" + Guid.NewGuid().ToString("N"));
                var store = new Storage(path);
                try
                {
                    CheckImport(path);
                    store.Write("profiles.json", new List<Config>());
                    CheckWindow(store, args.FirstOrDefault(arg => arg != "--desktop"));
                    if (args.Contains("--desktop")) Desktop(store);
                }
                finally
                {
                    if (Directory.Exists(path))
                    {
                        File.Delete(Path.Combine(path, "profiles.json"));
                        File.Delete(Path.Combine(path, "settings.json"));
                        Directory.Delete(path);
                    }
                }
                Console.WriteLine("Passed {0} checks.", checks);
                return 0;
            }
            catch (Exception e) { Console.Error.WriteLine(e); return 1; }
        }
    }
}
