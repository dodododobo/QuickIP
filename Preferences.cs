using Microsoft.Win32;
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;

namespace QuickIP
{
    public sealed class Preferences
    {
        public string Theme { get; set; }
        public bool AskBefore { get; set; }
        public bool Notify { get; set; }
        public bool Remember { get; set; }
        public Guid AdapterId { get; set; }

        public Preferences()
        {
            Theme = "System";
            Remember = AskBefore = Notify = true;
        }
    }

    // A logon trigger runs the same administrator application in the user's interactive session.
    internal static class LoginTask
    {
        const string Description = "QuickIP · 登录后在系统托盘运行";
        const int InteractiveToken = 3;
        static readonly string User = WindowsIdentity.GetCurrent().User.Value;
        static readonly string Name = "QuickIP-" + User;

        static dynamic Connect()
        {
            dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service", true));
            service.Connect();
            return service;
        }

        static object Find(dynamic folder)
        {
            try
            {
                dynamic task = folder.GetTask(Name);
                if (task.Definition.RegistrationInfo.Description != Description)
                    throw new InvalidOperationException("存在同名的其他计划任务。");
                return task;
            }
            catch (FileNotFoundException) { return null; }
            catch (COMException e)
            {
                if (e.ErrorCode == unchecked((int)0x80070002)) return null;
                throw;
            }
        }

        internal static bool Enabled()
        {
            dynamic task = Find(Connect().GetFolder("\\"));
            return task != null && task.Enabled;
        }

        internal static void Set(bool enabled)
        {
            dynamic scheduler = Connect();
            dynamic folder = scheduler.GetFolder("\\");
            dynamic existing = Find(folder);
            if (!enabled)
            {
                if (existing != null) folder.DeleteTask(Name, 0);
                return;
            }
            object definition = Definition(scheduler);
            folder.RegisterTaskDefinition(Name, definition, existing == null ? 2 : 4, User, null, InteractiveToken);
        }

        internal static object Definition(dynamic scheduler)
        {
            dynamic task = scheduler.NewTask(0);
            task.RegistrationInfo.Description = Description;
            task.Principal.UserId = User;
            task.Principal.LogonType = InteractiveToken;
            task.Principal.RunLevel = 1;
            task.Settings.DisallowStartIfOnBatteries = false;
            task.Settings.StopIfGoingOnBatteries = false;
            task.Settings.ExecutionTimeLimit = "PT0S";
            task.Settings.MultipleInstances = 2;
            dynamic trigger = task.Triggers.Create(9);
            trigger.UserId = User;
            dynamic action = task.Actions.Create(0);
            action.Path = Assembly.GetExecutingAssembly().Location;
            action.Arguments = "--tray";
            return task;
        }
    }

    internal sealed partial class Editor
    {
        const string SettingsFile = "settings.json";
        internal Preferences Options { get; private set; }
        internal bool Dark { get; private set; }
        bool settingsAvailable = true;

        [DllImport("dwmapi.dll")]
        static extern int DwmSetWindowAttribute(IntPtr window, int attribute, ref int value, int size);

        void SetupSettings()
        {
            try { Options = store.Read<Preferences>(SettingsFile) ?? new Preferences(); }
            catch (Exception e)
            {
                settingsAvailable = false;
                Options = new Preferences();
                Error("设置文件读取失败，已暂停保存偏好。\n" + e.Message);
            }
            if (Options.Theme != "Light" && Options.Theme != "Dark") Options.Theme = "System";
            wanted = Options.Remember ? Options.AdapterId : Guid.Empty;
            ApplyTheme();
            Window.SourceInitialized += delegate { UpdateTitleBar(); };
            Button("Theme").Click += delegate { CycleTheme(); };
            Button("Settings").Click += delegate { OpenSettings(); };
            Button("CloseSettings").Click += delegate { CloseSettings(); };
            foreach (string mode in new[] { "System", "Light", "Dark" })
            {
                string choice = mode;
                Radio(mode + "Mode").Click += delegate { SetTheme(choice); };
            }
            Get<CheckBox>("StartAtLogin").Click += delegate
            {
                var box = Get<CheckBox>("StartAtLogin");
                if (!SetLogin(box.IsChecked == true)) box.IsChecked = box.IsChecked != true;
            };
            Get<CheckBox>("Remember").Click += delegate
            {
                Options.Remember = Get<CheckBox>("Remember").IsChecked == true;
                SaveSettings();
            };
            Get<CheckBox>("ShowResults").Click += delegate
            {
                Options.Notify = Get<CheckBox>("ShowResults").IsChecked == true;
                SaveSettings();
            };
            Get<CheckBox>("AskBefore").Click += delegate
            {
                Options.AskBefore = Get<CheckBox>("AskBefore").IsChecked == true;
                SaveSettings();
            };
            Window.PreviewKeyDown += (s, e) =>
            {
                if (e.Key == System.Windows.Input.Key.Escape && Get<Grid>("Preferences").IsVisible)
                {
                    CloseSettings();
                    e.Handled = true;
                }
            };
        }

        void SaveSettings()
        {
            if (!settingsAvailable) return;
            Options.AdapterId = Options.Remember ? wanted : Guid.Empty;
            try { store.Write(SettingsFile, Options); }
            catch (Exception e) { Error("无法保存偏好设置。\n" + e.Message); }
        }

        internal void OpenSettings()
        {
            if (busy) return;
            ShowMain();
            var start = Get<CheckBox>("StartAtLogin");
            try
            {
                start.IsChecked = LoginTask.Enabled();
                start.IsEnabled = true;
                start.ToolTip = "登录后以管理员权限在托盘运行";
            }
            catch (Exception e)
            {
                start.IsEnabled = false;
                start.ToolTip = "无法访问任务计划程序：" + e.Message;
            }
            Get<CheckBox>("AskBefore").IsChecked = Options.AskBefore;
            Get<CheckBox>("Remember").IsChecked = Options.Remember;
            Get<CheckBox>("ShowResults").IsChecked = Options.Notify;
            Show("Preferences", true);
            Get<Grid>("Preferences").SetValue(System.Windows.Input.KeyboardNavigation.TabNavigationProperty,
                System.Windows.Input.KeyboardNavigationMode.Cycle);
            Button("CloseSettings").Focus();
        }

        void CloseSettings()
        {
            Show("Preferences", false);
            Button("Settings").Focus();
        }

        internal bool SetLogin(bool enable)
        {
            try
            {
                LoginTask.Set(enable);
                Get<CheckBox>("StartAtLogin").IsChecked = enable;
                return true;
            }
            catch (Exception e)
            {
                Error("开机自启设置失败。\n" + e.Message);
                return false;
            }
        }

        void CycleTheme()
        {
            SetTheme(Dark ? "Light" : "Dark");
        }

        internal void SetTheme(string mode)
        {
            Options.Theme = mode;
            ApplyTheme();
            SaveSettings();
        }

        internal void FollowSystem()
        {
            if (Options.Theme == "System" && Dark != IsSystemDark()) ApplyTheme();
        }

        static bool IsSystemDark()
        {
            return Convert.ToInt32(Registry.GetValue(
                @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "AppsUseLightTheme", 1)) == 0;
        }

        void Shade(string key, string light, string dark)
        {
            var brush = (SolidColorBrush)new BrushConverter().ConvertFromString(Dark ? dark : light);
            brush.Freeze();
            Window.Resources[key] = brush;
        }

        void UpdateTitleBar()
        {
            var handle = new WindowInteropHelper(Window).Handle;
            if (handle == IntPtr.Zero) return;
            int mode = Dark ? 1 : 0;
            DwmSetWindowAttribute(handle, 20, ref mode, sizeof(int));
        }

        void ApplyTheme()
        {
            Dark = Options.Theme == "Dark" || (Options.Theme == "System" && IsSystemDark());
            Shade("Canvas", "#F4F6FA", "#10151F");
            Shade("Surface", "#FFFFFF", "#1A2230");
            Shade("Ink", "#17253B", "#F1F5FC");
            Shade("Blue", "#205BE7", "#91B8FF");
            Shade("Accent", "#205BE7", "#2A61DE");
            Shade("Outline", "#D7DEEA", "#425066");
            Shade("Line", "#DFE5EF", "#303D50");
            Shade("Muted", "#586A82", "#AFBDD2");
            Shade("Secondary", "#445872", "#C8D4E9");
            Shade("Field", "#FBFCFE", "#121A26");
            Shade("Hover", "#F4F7FA", "#26354C");
            Shade("Active", "#EAF1FF", "#243C60");
            Shade("PanelFill", "#EFF3F8", "#111A28");
            Shade("Danger", "#A73B40", "#FF9D9D");
            Shade("Online", "#117553", "#64E6BA");
            Shade("OnlineFill", "#DCF5EA", "#173B35");
            Radio(Options.Theme + "Mode").IsChecked = true;
            Button("Theme").Content = Dark ? "\uE706" : "\uE708";
            Button("Theme").ToolTip = Dark ? "切换至浅色" : "切换至深色";
            if (Quick != null) QuickGet<Button>("QuickTheme").Content = Button("Theme").Content;
            UpdateTitleBar();
        }
    }
}
