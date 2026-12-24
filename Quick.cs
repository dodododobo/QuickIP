using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using Forms = System.Windows.Forms;

namespace QuickIP
{
    internal sealed partial class Editor
    {
        internal Window Quick { get; private set; }
        bool syncingQuick;
        System.Drawing.Point anchor;
        Guid tempCard;
        bool lastDhcp;

        T QuickGet<T>(string name) where T : FrameworkElement { return (T)Quick.FindName(name); }

        void SetupQuick()
        {
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("Quick.xaml"))
                Quick = (Window)XamlReader.Load(stream);
            Quick.Resources.MergedDictionaries.Add(Window.Resources);
            QuickGet<Button>("QuickTheme").Content = Button("Theme").Content;
            QuickGet<Button>("QuickTheme").Click += delegate { CycleTheme(); };
            QuickGet<Button>("QuickSettings").Click += delegate { OpenSettings(); };
            QuickGet<Button>("Open").Click += delegate { ShowMain(); };
            QuickGet<Button>("QuickRestore").Click += delegate { Apply(false, true, null, true); };
            QuickGet<Button>("Temporary").Click += delegate { Temporary(true); };
            QuickGet<Button>("CancelTemp").Click += delegate { Temporary(false); };
            QuickGet<Button>("UseTemp").Click += delegate { ApplyTemporary(); };
            QuickGet<RadioButton>("Append").Checked += delegate { UpdateTempHelp(); };
            QuickGet<RadioButton>("Replace").Checked += delegate { UpdateTempHelp(); };
            QuickGet<ComboBox>("QuickCards").SelectionChanged += delegate
            {
                if (syncingQuick || busy) return;
                var card = QuickGet<ComboBox>("QuickCards").SelectedItem as Adapter;
                if (card != null) cards.SelectedItem = card;
            };
            Quick.Deactivated += delegate { if (!busy) Quick.Hide(); };
            Quick.PreviewKeyDown += (s, e) =>
            {
                if (e.Key == Key.Escape && !busy) Quick.Hide();
            };
            Quick.SizeChanged += delegate { if (Quick.IsVisible) PositionQuick(); };
        }

        internal void ShowMain()
        {
            Quick.Hide();
            FollowSystem();
            if (Window.WindowState == WindowState.Minimized) Window.WindowState = WindowState.Normal;
            Window.Show();
            Window.Activate();
        }

        internal void ShowQuick(bool refresh = true)
        {
            if (refresh && !busy)
            {
                RefreshCards(true);
                FollowSystem();
                Temporary(false);
            }
            anchor = Forms.Cursor.Position;
            new WindowInteropHelper(Quick).EnsureHandle();
            PositionQuick();
            Quick.Show();
            Quick.Activate();
        }

        void PositionQuick()
        {
            var source = PresentationSource.FromVisual(Quick);
            if (source == null || source.CompositionTarget == null) return;
            var matrix = source.CompositionTarget.TransformFromDevice;
            var area = Forms.Screen.FromPoint(anchor).WorkingArea;
            var start = matrix.Transform(new Point(area.Left, area.Top));
            var end = matrix.Transform(new Point(area.Right, area.Bottom));
            var point = matrix.Transform(new Point(anchor.X, anchor.Y));
            Quick.MaxHeight = end.Y - start.Y;
            double height = Quick.ActualHeight > 0 ? Quick.ActualHeight : 420;
            Quick.Left = Math.Max(start.X, Math.Min(point.X - Quick.Width / 2, end.X - Quick.Width));
            double y = point.Y < (start.Y + end.Y) / 2 ? point.Y + 4 : point.Y - height - 4;
            Quick.Top = Math.Max(start.Y, Math.Min(y, end.Y - height));
        }

        void QuickMessage(string text, bool error = true)
        {
            var block = QuickGet<TextBlock>("QuickMessage");
            block.Text = text;
            block.SetResourceReference(TextBlock.ForegroundProperty, error ? "Danger" : "Muted");
            block.Visibility = text == "" ? Visibility.Collapsed : Visibility.Visible;
        }

        internal static string[] Addresses(Snapshot state)
        {
            return state.Settings.Dhcp ? state.LiveIPs :
                state.Settings.Addresses.Select(a => a.ToString()).ToArray();
        }

        internal static bool Matches(Config profile, Snapshot state)
        {
            return state != null && profile.SameIP(state.Settings) && profile.Dns.SequenceEqual(state.Settings.Dns);
        }

        void RefreshQuick()
        {
            var combo = QuickGet<ComboBox>("QuickCards");
            syncingQuick = true;
            combo.ItemsSource = cards.ItemsSource;
            combo.SelectedItem = Card;
            combo.ToolTip = cards.ToolTip;
            syncingQuick = false;
            var label = QuickGet<TextBlock>("QuickState");
            bool connected = actual != null && actual.Connected;
            label.Text = actual == null ? "请选择可用网卡" : connected ? "●  已连接" : "○  未连接";
            label.SetResourceReference(TextBlock.ForegroundProperty, connected ? "Online" : "Muted");
            QuickGet<TextBlock>("QuickMode").Text = actual == null ? "" : actual.Settings.Dhcp ? "DHCP" : "静态";
            var addresses = actual == null ? new string[0] : Addresses(actual);
            QuickGet<TextBlock>("QuickAddresses").Text = addresses.Length == 0 ? "—" : string.Join("\n", addresses);
            bool available = actual != null && actual.Warning == "";
            QuickGet<Button>("Temporary").IsEnabled = available;
            QuickGet<Button>("QuickRestore").IsEnabled = actual != null;
            if (tempCard != Guid.Empty && (!available || tempCard != Card.Id || lastDhcp != actual.Settings.Dhcp))
                Temporary(false);
            var list = QuickGet<StackPanel>("QuickProfiles");
            list.Children.Clear();
            foreach (var profile in saved) AddShortcut(list, profile, profile.Name, available);
            AddShortcut(list, automatic, "自动获取 DHCP", available);
            if (!available) QuickMessage(actual == null ? status.Text : actual.Warning);
        }

        void AddShortcut(StackPanel list, Config profile, string name, bool enabled)
        {
            bool active = Matches(profile, actual);
            var row = new DockPanel();
            var mark = new TextBlock { Text = active ? "✓" : "›", FontSize = 16, VerticalAlignment = VerticalAlignment.Center };
            DockPanel.SetDock(mark, Dock.Right);
            row.Children.Add(mark);
            row.Children.Add(new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center });
            var button = new Button { Content = row, ToolTip = profile.Describe(false), Height = 38,
                Margin = new Thickness(0, 1, 0, 1), Padding = new Thickness(12, 0, 12, 0),
                HorizontalContentAlignment = HorizontalAlignment.Stretch,
                BorderBrush = Brushes.Transparent, IsEnabled = enabled };
            button.SetResourceReference(Control.ForegroundProperty, active ? "Blue" : "Ink");
            button.SetResourceReference(Control.BackgroundProperty, active ? "Active" : "Surface");
            button.Click += delegate { Apply(false, false, profile, true); };
            list.Children.Add(button);
        }

        void Temporary(bool show)
        {
            QuickGet<StackPanel>("TempForm").Visibility = show ? Visibility.Visible : Visibility.Collapsed;
            QuickGet<StackPanel>("SwitchList").Visibility = show ? Visibility.Collapsed : Visibility.Visible;
            QuickMessage(actual == null ? status.Text : actual.Warning);
            tempCard = show ? Card.Id : Guid.Empty;
            if (!show) return;
            lastDhcp = actual.Settings.Dhcp;
            QuickGet<RadioButton>("Append").IsEnabled = !lastDhcp;
            QuickGet<RadioButton>(lastDhcp ? "Replace" : "Append").IsChecked = true;
            var input = QuickGet<TextBox>("TempIP");
            input.Clear();
            input.Focus();
            UpdateTempHelp();
        }

        void UpdateTempHelp()
        {
            QuickGet<TextBlock>("TempHelp").Text = lastDhcp ?
                "将关闭 DHCP 并设置静态 IP，无默认网关。保留 DNS 设置。" :
                QuickGet<RadioButton>("Append").IsChecked == true ?
                "保留原有 IP、默认网关和 DNS。" : "将替换全部地址，清除默认网关，保留 DNS。";
        }

        internal static Config MakeTemporary(Config current, string ip, string mask, bool append)
        {
            if (append && current.Dhcp) throw new InvalidOperationException("DHCP 网卡需切换为静态地址。");
            var target = new Config { Dns = new List<string>(current.Dns) };
            if (append)
            {
                target.Gateway = current.Gateway;
                target.Addresses.AddRange(current.Addresses.Select(a => new Address { IP = a.IP, Mask = a.Mask }));
            }
            target.Addresses.Add(new Address { IP = ip.Trim(), Mask = mask.Trim() });
            target.Validate(false);
            return target;
        }

        void ApplyTemporary()
        {
            if (actual == null || tempCard != Card.Id) { QuickMessage("目标网卡已变化，请重新选择。"); return; }
            try
            {
                var target = MakeTemporary(actual.Settings, QuickGet<TextBox>("TempIP").Text,
                    QuickGet<TextBox>("TempMask").Text, QuickGet<RadioButton>("Append").IsChecked == true);
                Apply(false, false, target, true);
            }
            catch (FormatException e) { QuickMessage(e.Message); }
        }
    }
}
