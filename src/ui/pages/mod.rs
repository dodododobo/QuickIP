//! Dedicated WinUI 3 NavigationView Pages (`Profiles`, `Adapter`, `Diagnostics`, `Settings`).

pub mod adapter;
pub mod diagnostics;
pub mod profiles;
pub mod settings;

use crate::ui::controls::winui_infobar;
use crate::ui::tokens::WinUiTokens;
use crate::ui::view_model::QuickIpViewModel;
use egui::Ui;

/// Renders the shared dismissible inline WinUI 3 `InfoBar` if present in the ViewModel.
pub fn render_status_infobar(ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    if let Some(info) = vm.info_bar.clone() {
        let out = winui_infobar(
            ui,
            tokens,
            info.severity,
            &info.title,
            &info.message,
            None,
            true,
        );
        if out.dismissed {
            vm.clear_info();
        }
        ui.add_space(6.0);
    }
}
