using Microsoft.Win32;
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Linq;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using Drawing = System.Drawing;
using Forms = System.Windows.Forms;

namespace QuickIP
{
    internal sealed class Tray : IDisposable
    {
        const int Callback = 0x8000 + 41;
        const uint Add = 0, Modify = 1, Delete = 2;
        const uint Message = 1, Icon = 2, Tip = 4, Info = 16;
        const int LeftUp = 0x202, DoubleClick = 0x203, RightUp = 0x205;
        readonly int taskbarCreated = RegisterWindowMessage("TaskbarCreated");
        readonly Editor editor;
        readonly HwndSource source;
        readonly Dictionary<string, IntPtr> icons = new Dictionary<string, IntPtr>();
        readonly DispatcherTimer click = new DispatcherTimer();
        readonly DispatcherTimer refresh = new DispatcherTimer();
        readonly DispatcherTimer watch = new DispatcherTimer();
        Forms.ContextMenuStrip menu;
        internal Forms.ContextMenuStrip Menu { get { return menu; } }
        NotifyData data;
        bool registered;
        bool afterDoubleClick;
        bool exiting;
        bool exitPending;
        bool disposed;
        Guid? failedCard;

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct NotifyData
        {
            internal int Size;
            internal IntPtr Window;
            internal uint Id, Flags, MessageId;
            internal IntPtr IconHandle;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] internal string Tooltip;
            internal uint State, StateMask;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] internal string Body;
            internal uint Timeout;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] internal string Title;
            internal uint InfoFlags;
            internal Guid Guid;
            internal IntPtr BalloonIcon;
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern bool Shell_NotifyIcon(uint action, ref NotifyData data);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern int RegisterWindowMessage(string name);
        [DllImport("user32.dll")]
        static extern bool DestroyIcon(IntPtr handle);
        [DllImport("user32.dll")]
        static extern bool SetForegroundWindow(IntPtr handle);

        internal Tray(Editor owner)
        {
            editor = owner;
            var handle = new WindowInteropHelper(owner.Window).EnsureHandle();
            source = HwndSource.FromHwnd(handle);
            source.AddHook(Messages);
            data = new NotifyData { Size = Marshal.SizeOf(typeof(NotifyData)), Window = handle, Id = 1,
                MessageId = Callback };
            editor.Window.Closing += HideOnClose;
            editor.Quick.Closing += HideOnClose;
            editor.Window.StateChanged += OnState;
            editor.Updated += UpdateIcon;
            editor.Result += Notify;
            editor.Idle += AfterOperation;
            click.Interval = TimeSpan.FromMilliseconds(Forms.SystemInformation.DoubleClickTime);
            click.Tick += delegate { click.Stop(); editor.ShowQuick(); };
            refresh.Interval = TimeSpan.FromMilliseconds(500);
            refresh.Tick += delegate { refresh.Stop(); Refresh(); };
            watch.Interval = TimeSpan.FromSeconds(15);
            watch.Tick += delegate { Refresh(); };
            NetworkChange.NetworkAddressChanged += NetworkChanged;
            NetworkChange.NetworkAvailabilityChanged += AvailabilityChanged;
            SystemEvents.UserPreferenceChanged += PreferencesChanged;
            watch.Start();
            UpdateIcon();
        }

        void OnState(object sender, EventArgs e)
        {
            if (editor.Window.WindowState == WindowState.Minimized && registered)
                editor.Window.Hide();
        }

        void HideOnClose(object sender, CancelEventArgs e)
        {
            if (exiting) return;
            e.Cancel = true;
            if (registered || sender == editor.Quick) ((Window)sender).Hide();
            else
            {
                UpdateIcon();
                if (!registered) MessageBox.Show(editor.Window, "通知区域不可用，正在重试注册图标。", "QuickIP");
                else editor.Window.Hide();
            }
        }

        internal void RequestExit()
        {
            if (editor.Busy) { exitPending = true; return; }
            exiting = true;
            Dispose();
            Application.Current.Shutdown();
        }

        void AfterOperation()
        {
            if (exitPending) RequestExit();
        }

        void NetworkChanged(object sender, EventArgs e) { ScheduleRefresh(); }
        void AvailabilityChanged(object sender, NetworkAvailabilityEventArgs e) { ScheduleRefresh(); }
        void PreferencesChanged(object sender, UserPreferenceChangedEventArgs e) { ScheduleRefresh(); }

        void ScheduleRefresh()
        {
            editor.Window.Dispatcher.BeginInvoke(new Action(delegate
            {
                if (disposed) return;
                refresh.Stop();
                refresh.Start();
            }));
        }

        void Refresh()
        {
            if (disposed || editor.Busy || (menu != null && menu.Visible)) return;
            editor.FollowSystem();
            editor.RefreshCards(true);
        }

        IntPtr Messages(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
        {
            if (message == taskbarCreated && message != 0)
            {
                registered = false;
                ScheduleRefresh();
            }
            if (message != Callback || wParam.ToInt64() != data.Id) return IntPtr.Zero;
            handled = true;
            switch (lParam.ToInt64())
            {
                case LeftUp:
                    if (afterDoubleClick) { afterDoubleClick = false; break; }
                    click.Stop();
                    click.Start();
                    break;
                case DoubleClick:
                    click.Stop();
                    afterDoubleClick = true;
                    editor.ShowMain();
                    break;
                case RightUp:
                    click.Stop();
                    OpenMenu();
                    break;
            }
            return IntPtr.Zero;
        }

        internal static string IconColor(Snapshot state, bool error)
        {
            if (error || (state != null && (state.Duplicate || state.Warning != ""))) return "#DB4848";
            if (state == null || !state.Connected) return "#E28A22";
            return state.Settings.Dhcp ? "#15A06D" : "#316EEE";
        }

        static string Limit(string value, int max)
        {
            return value.Length <= max ? value : value.Substring(0, max - 1) + "…";
        }

        internal static string Tooltip(Adapter card, Snapshot state)
        {
            if (card == null) return "QuickIP · 请重新选择网卡";
            string title = "QuickIP · " + card.Name;
            if (state == null) return Limit(title + "\n配置读取失败", 127);
            var ips = Editor.Addresses(state);
            var dns = state.Settings.Dns.Count == 0 ? state.LiveDns : state.Settings.Dns.ToArray();
            return Limit(title + (state.Connected ? "" : " · 未连接") +
                "\n" + (ips.Length == 0 ? "暂无地址" : string.Join("\n", ips)) +
                "\nDNS：" + (dns.Length == 0 ? "自动" : string.Join(", ", dns)), 127);
        }

        internal static IntPtr CreateIcon(string color)
        {
            using (var bitmap = new Drawing.Bitmap(32, 32))
            using (var graphics = Drawing.Graphics.FromImage(bitmap))
            using (var fill = new Drawing.SolidBrush(Drawing.ColorTranslator.FromHtml(color)))
            using (var pen = new Drawing.Pen(Drawing.Color.White, 2.6f))
            {
                graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
                graphics.FillEllipse(fill, 0, 0, 32, 32);
                pen.LineJoin = Drawing.Drawing2D.LineJoin.Round;
                graphics.DrawLines(pen, new[] { new Drawing.Point(6, 12), new Drawing.Point(24, 12), new Drawing.Point(19, 7) });
                graphics.DrawLines(pen, new[] { new Drawing.Point(26, 20), new Drawing.Point(8, 20), new Drawing.Point(13, 25) });
                return bitmap.GetHicon();
            }
        }

        void UpdateIcon()
        {
            if (disposed) return;
            var card = editor.SelectedCard;
            string color = IconColor(editor.Current, card != null && (card.Id == failedCard || editor.Current == null));
            if (!icons.ContainsKey(color)) icons.Add(color, CreateIcon(color));
            data.IconHandle = icons[color];
            data.Flags = Message | Icon | Tip;
            data.Tooltip = Tooltip(editor.SelectedCard, editor.Current);
            registered = Shell_NotifyIcon(registered ? Modify : Add, ref data) ||
                Shell_NotifyIcon(registered ? Add : Modify, ref data);
            if (!registered && !editor.Window.IsVisible) editor.ShowMain();
        }

        void Notify(string text, bool success)
        {
            failedCard = success || editor.SelectedCard == null ? (Guid?)null : editor.SelectedCard.Id;
            UpdateIcon();
            if (!registered || !editor.Options.Notify) return;
            data.Flags = Info;
            data.Title = success ? "QuickIP · 配置已更新" : "QuickIP · 切换失败";
            data.Body = Limit(text, 255);
            data.InfoFlags = success ? 1u : 3u;
            if (!Shell_NotifyIcon(Modify, ref data)) ScheduleRefresh();
        }

        Forms.ToolStripMenuItem Item(Forms.ToolStripItemCollection parent, string title, Action action)
        {
            var item = new Forms.ToolStripMenuItem(title.Replace("&", "&&"));
            item.ForeColor = menu.ForeColor;
            item.BackColor = menu.BackColor;
            item.Padding = new Forms.Padding(4, 5, 4, 5);
            if (action != null) item.Click += delegate
            {
                editor.Window.Dispatcher.BeginInvoke(new Action(delegate { if (!disposed) action(); }));
            };
            parent.Add(item);
            return item;
        }

        void Use(Config profile)
        {
            if (editor.Busy) return;
            editor.ShowQuick();
            if (editor.Current != null) editor.Apply(false, false, profile, true);
        }

        void OpenMenu()
        {
            if (menu != null) menu.Dispose();
            Refresh();
            menu = new Forms.ContextMenuStrip();
            menu.BackColor = Drawing.ColorTranslator.FromHtml(editor.Dark ? "#1A2230" : "#FFFFFF");
            menu.ForeColor = Drawing.ColorTranslator.FromHtml(editor.Dark ? "#F1F5FC" : "#17253B");
            menu.Renderer = new MenuRenderer(menu.BackColor, editor.Dark);
            var items = menu.Items;
            Item(items, "打开主界面", editor.ShowMain);
            Item(items, "快速配置", delegate { editor.ShowQuick(); });
            items.Add(new Forms.ToolStripSeparator());
            var profiles = Item(items, "切换网络方案", null);
            profiles.DropDown.BackColor = menu.BackColor;
            profiles.DropDown.Renderer = menu.Renderer;
            foreach (var entry in editor.Profiles)
            {
                var profile = entry;
                var shortcut = Item(profiles.DropDownItems, profile.Name, delegate { Use(profile); });
                shortcut.Checked = Editor.Matches(profile, editor.Current);
            }
            bool ready = !editor.Busy && editor.Current != null && editor.Current.Warning == "";
            profiles.Enabled = ready && profiles.DropDownItems.Count > 0;
            Item(items, "恢复自动获取", delegate { Use(new Config { Dhcp = true }); }).Enabled = ready;
            items.Add(new Forms.ToolStripSeparator());
            var themes = Item(items, "外观主题", null);
            themes.DropDown.BackColor = menu.BackColor;
            themes.DropDown.Renderer = menu.Renderer;
            foreach (string style in new[] { "System", "Light", "Dark" })
            {
                string choice = style;
                string label = choice == "System" ? "跟随系统" : choice == "Light" ? "浅色" : "深色";
                Item(themes.DropDownItems, label, delegate { editor.SetTheme(choice); }).Checked = editor.Options.Theme == choice;
            }
            var login = Item(items, "开机自动启动", null);
            try
            {
                bool enabled = LoginTask.Enabled();
                login.Checked = enabled;
                login.Click += delegate { editor.SetLogin(!enabled); };
            }
            catch (Exception e) { login.Enabled = false; login.ToolTipText = e.Message; }
            Item(items, "设置", editor.OpenSettings).Enabled = !editor.Busy;
            items.Add(new Forms.ToolStripSeparator());
            Item(items, exitPending ? "操作完成后退出" : "退出", RequestExit);
            SetForegroundWindow(data.Window);
            menu.Show(Forms.Cursor.Position);
            SetForegroundWindow(menu.Handle);
        }

        sealed class MenuRenderer : Forms.ToolStripProfessionalRenderer
        {
            readonly Drawing.Color background;
            readonly Drawing.Color highlight;
            internal MenuRenderer(Drawing.Color color, bool dark)
            {
                background = color;
                highlight = Drawing.ColorTranslator.FromHtml(dark ? "#294166" : "#EAF1FF");
                RoundedEdges = false;
            }
            protected override void OnRenderToolStripBackground(Forms.ToolStripRenderEventArgs e)
            {
                e.Graphics.Clear(background);
            }
            protected override void OnRenderImageMargin(Forms.ToolStripRenderEventArgs e)
            {
                using (var brush = new Drawing.SolidBrush(background)) e.Graphics.FillRectangle(brush, e.AffectedBounds);
            }
            protected override void OnRenderMenuItemBackground(Forms.ToolStripItemRenderEventArgs e)
            {
                if (!e.Item.Selected) return;
                using (var brush = new Drawing.SolidBrush(highlight))
                    e.Graphics.FillRectangle(brush, 0, 0, e.Item.Width, e.Item.Height);
            }
            protected override void OnRenderArrow(Forms.ToolStripArrowRenderEventArgs e)
            {
                e.ArrowColor = e.Item.ForeColor;
                base.OnRenderArrow(e);
            }
        }

        public void Dispose()
        {
            if (disposed) return;
            disposed = true;
            NetworkChange.NetworkAddressChanged -= NetworkChanged;
            NetworkChange.NetworkAvailabilityChanged -= AvailabilityChanged;
            SystemEvents.UserPreferenceChanged -= PreferencesChanged;
            editor.Window.Closing -= HideOnClose;
            editor.Quick.Closing -= HideOnClose;
            editor.Window.StateChanged -= OnState;
            editor.Updated -= UpdateIcon;
            editor.Result -= Notify;
            editor.Idle -= AfterOperation;
            click.Stop();
            refresh.Stop();
            watch.Stop();
            if (menu != null) menu.Dispose();
            if (registered) Shell_NotifyIcon(Delete, ref data);
            if (!source.IsDisposed) source.RemoveHook(Messages);
            foreach (var icon in icons.Values) DestroyIcon(icon);
        }
    }
}
