#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cpui::{App, Bitmap, IconName, Options, Ui};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW, SW_SHOWNORMAL,
};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const MENU_KEY: &str = "CopyFullPath";
const ICON_FILE_NAME: &str = env!("ICON_FILE_NAME");
const GITHUB_URL: &str = "https://github.com/ShineByHui/copy-full-path.git";
const MENU_LABEL: &str = "复制绝对路径";
const SCOPES: [&str; 3] = ["*", "Directory", "Drive"];
const CLASSES_KEY: &str = r"Software\Classes";
const CONFIG_KEY: &str = r"Software\CopyFullPath";
const FORMAT_VALUE: &str = "Format";
const QUOTE_VALUE: &str = "Quote";

#[derive(Debug, Default, PartialEq, Clone, Copy)]
enum Separator {
    #[default]
    Backslash,
    ForwardSlash,
}

impl Separator {
    fn as_str(self) -> &'static str {
        match self {
            Separator::Backslash => "backslash",
            Separator::ForwardSlash => "forward_slash",
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
struct CopyConfig {
    separator: Separator,
    quoted: bool,
}

impl CopyConfig {
    fn apply(self, path: &str) -> String {
        let text = match self.separator {
            Separator::Backslash => path.replace('/', "\\"),
            Separator::ForwardSlash => path.replace('\\', "/"),
        };
        if self.quoted {
            format!("\"{text}\"")
        } else {
            text
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum InstallState {
    Missing,
    Installed,
    Stale,
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Page {
    #[default]
    Settings,
    About,
}

fn command_for(exe: &Path) -> String {
    format!("\"{}\" --copy \"%1\"", exe.display())
}

fn icon_for(exe: &Path) -> String {
    format!("\"{}\",0", exe.display())
}

// 优先用 exe 同目录下随安装包分发的哈希 ico：路径随图标内容变化，避免 Explorer 缓存旧菜单图标
fn icon_value_for(exe: &Path) -> String {
    if let Some(dir) = exe.parent() {
        let ico = dir.join(ICON_FILE_NAME);
        if ico.is_file() {
            return format!("\"{}\"", ico.display());
        }
    }
    icon_for(exe)
}

#[derive(Clone)]
struct Registry {
    classes_key: String,
    config_key: String,
    exe: Option<PathBuf>,
}

impl Registry {
    fn system() -> Self {
        Self {
            classes_key: CLASSES_KEY.to_string(),
            config_key: CONFIG_KEY.to_string(),
            exe: std::env::current_exe().ok(),
        }
    }

    fn menu_key(&self, scope: &str) -> String {
        format!(r"{}\{scope}\shell\{MENU_KEY}", self.classes_key)
    }

    fn command(&self) -> Option<String> {
        self.exe.as_deref().map(command_for)
    }

    fn install_state(&self) -> InstallState {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let expected = self.command();
        let mut existing = 0;
        let mut matching = 0;

        for scope in SCOPES {
            let Ok(key) = hkcu.open_subkey(self.menu_key(scope)) else {
                continue;
            };
            existing += 1;
            let cmd = key
                .open_subkey("command")
                .ok()
                .and_then(|cmd_key| cmd_key.get_value::<String, _>("").ok());
            if let Some(expected) = &expected
                && cmd.as_deref() == Some(expected.as_str())
            {
                matching += 1;
            }
        }

        if existing == 0 {
            InstallState::Missing
        } else if matching == SCOPES.len() {
            InstallState::Installed
        } else {
            InstallState::Stale
        }
    }

    fn install(&self) -> io::Result<()> {
        let exe = self.exe.as_deref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "无法获取当前程序路径")
        })?;
        let cmd = command_for(exe);
        let icon = icon_value_for(exe);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        for scope in SCOPES {
            let base = self.menu_key(scope);
            let (key, _) = hkcu.create_subkey(&base)?;
            key.set_value("", &MENU_LABEL)?;
            key.set_value("Icon", &icon)?;

            let (cmd_key, _) = hkcu.create_subkey(format!(r"{base}\command"))?;
            cmd_key.set_value("", &cmd)?;
        }
        Ok(())
    }

    fn uninstall(&self) -> io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for scope in SCOPES {
            let _ = hkcu.delete_subkey_all(self.menu_key(scope));
        }
        Ok(())
    }

    fn load_config(&self) -> CopyConfig {
        let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&self.config_key) else {
            return CopyConfig::default();
        };
        let mut config = CopyConfig::default();
        match key.get_value::<String, _>(FORMAT_VALUE).ok().as_deref() {
            Some("forward_slash") => config.separator = Separator::ForwardSlash,
            Some("quoted") => config.quoted = true,
            _ => {}
        }
        if let Ok(quote) = key.get_value::<String, _>(QUOTE_VALUE) {
            config.quoted = quote == "1";
        }
        config
    }

    fn save_config(&self, config: CopyConfig) -> io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(&self.config_key)?;
        key.set_value(FORMAT_VALUE, &config.separator.as_str())?;
        let quoted = if config.quoted { "1" } else { "0" };
        key.set_value(QUOTE_VALUE, &quoted)?;
        Ok(())
    }
}

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let mut last_err = String::new();
    for attempt in 0..3 {
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
            Ok(()) => return Ok(()),
            Err(err) => last_err = err.to_string(),
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Err(last_err)
}

fn show_error_box(title: &str, message: &str) {
    let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

fn open_url(url: &str) {
    let operation: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

struct ManagerApp {
    registry: Registry,
    state: InstallState,
    config: CopyConfig,
    icon: Option<Bitmap>,
    page: Page,
    error: Option<String>,
}

impl ManagerApp {
    fn new(registry: Registry) -> Self {
        let state = registry.install_state();
        let config = registry.load_config();
        Self {
            registry,
            state,
            config,
            icon: Bitmap::from_png(include_bytes!("../assets/icon.png")).ok(),
            page: Page::Settings,
            error: None,
        }
    }
}

impl Default for ManagerApp {
    fn default() -> Self {
        Self::new(Registry::system())
    }
}

impl App for ManagerApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().fill().p(24).gap(14).children(|ui| {
            ui.row().w_fill().items_center().gap(14).children(|ui| {
                if let Some(icon) = &self.icon {
                    ui.image(icon).size(48, 48).alt("CopyFullPath");
                }
                ui.column().gap(2).children(|ui| {
                    ui.heading("CopyFullPath");
                    ui.text("右键一键复制文件或文件夹的完整路径")
                        .muted()
                        .text_sm();
                });
            });

            let tabs = [(Page::Settings, "设置"), (Page::About, "关于")];
            let _ = ui.tabs(&mut self.page, &tabs).line().changed();

            ui.scroll().fill().gap(16).children(|ui| match self.page {
                Page::Settings => self.settings_ui(ui),
                Page::About => self.about_ui(ui),
            });
        });
    }
}

impl ManagerApp {
    fn settings_ui(&mut self, ui: &mut Ui<'_>) {
        ui.card().gap(14).children(|ui| {
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.column().w_fill().gap(4).children(|ui| {
                    ui.text("右键菜单").muted().text_sm();
                    let detail = match self.state {
                        InstallState::Installed => "已添加到文件、文件夹和磁盘",
                        InstallState::Stale => "程序路径已变化或安装不完整，请重新安装",
                        InstallState::Missing => "尚未添加到系统右键菜单",
                    };
                    ui.text(detail);
                });
                match self.state {
                    InstallState::Installed => {
                        ui.badge("已启用").success().icon(IconName::Success);
                    }
                    InstallState::Stale => {
                        ui.badge("需重新安装").warning().icon(IconName::Warning);
                    }
                    InstallState::Missing => {
                        ui.badge("未安装");
                    }
                }
            });

            ui.row().w_fill().gap(8).children(|ui| {
                let installed = self.state == InstallState::Installed;
                let label = if installed {
                    "重新安装"
                } else {
                    "安装到右键菜单"
                };
                let icon = if installed {
                    IconName::RotateCcw
                } else {
                    IconName::Download
                };
                if ui.button(label).primary().icon(icon).w_fill().clicked() {
                    match self.registry.install() {
                        Ok(()) => self.error = None,
                        Err(err) => self.error = Some(format!("安装失败：{err}")),
                    }
                    self.state = self.registry.install_state();
                }
                if ui
                    .button("卸载")
                    .outline()
                    .icon(IconName::Trash)
                    .w_fill()
                    .disabled(self.state == InstallState::Missing)
                    .clicked()
                {
                    match self.registry.uninstall() {
                        Ok(()) => self.error = None,
                        Err(err) => self.error = Some(format!("卸载失败：{err}")),
                    }
                    self.state = self.registry.install_state();
                }
            });
        });

        ui.card().gap(12).children(|ui| {
            ui.column().gap(4).children(|ui| {
                ui.text("复制格式").font_bold();
                ui.text("选择路径分隔符，可选是否在路径外加双引号")
                    .muted()
                    .text_sm();
            });

            let separator_changed = ui
                .segmented(&mut self.config.separator)
                .w_fill()
                .aria_label("路径分隔符")
                .children(|group| {
                    group.item(Separator::Backslash, r"反斜杠 C:\foo");
                    group.item(Separator::ForwardSlash, r"正斜杠 C:/foo");
                });

            let quoted_changed = ui
                .row()
                .w_fill()
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.column().gap(2).children(|ui| {
                        ui.text("带双引号");
                        ui.text("复制结果前后加上双引号").muted().text_sm();
                    });
                    ui.switch(&mut self.config.quoted, "")
                        .aria_label("带双引号")
                        .changed()
                });

            if separator_changed || quoted_changed {
                match self.registry.save_config(self.config) {
                    Ok(()) => self.error = None,
                    Err(err) => self.error = Some(format!("保存格式失败：{err}")),
                }
            }

            ui.column()
                .w_fill()
                .gap(4)
                .px(12)
                .py(10)
                .bg_muted()
                .rounded_md()
                .children(|ui| {
                    ui.text("预览").muted().text_sm();
                    ui.text(self.config.apply(r"C:\Users\demo\file.txt"))
                        .mono()
                        .text_sm();
                });
        });

        let error_closed = match &self.error {
            Some(err) => ui.alert(err).danger().closable().closed(),
            None => false,
        };
        if error_closed {
            self.error = None;
        }

        ui.column().gap(2).children(|ui| {
            ui.text("安装后，在文件、文件夹或磁盘上右键即可看到「复制绝对路径」。")
                .muted()
                .text_sm();
            ui.text("Windows 11 中位于「显示更多选项」菜单内。")
                .muted()
                .text_sm();
        });
    }

    fn about_ui(&mut self, ui: &mut Ui<'_>) {
        ui.card().gap(14).children(|ui| {
            ui.row().w_fill().items_center().gap(14).children(|ui| {
                if let Some(icon) = &self.icon {
                    ui.image(icon).size(64, 64).alt("CopyFullPath");
                }
                ui.column().gap(4).children(|ui| {
                    ui.text("CopyFullPath").font_bold();
                    ui.text(format_args!("版本 {}", env!("CARGO_PKG_VERSION")))
                        .muted()
                        .text_sm();
                });
            });
            ui.text("右键一键复制文件或文件夹的完整路径，支持反斜杠与正斜杠切换，并可选择在路径外加双引号。")
                .muted()
                .text_sm();
        });

        ui.card().gap(10).children(|ui| {
            ui.text("应用信息").font_bold();
            info_row(ui, "菜单名称", MENU_LABEL, false);
            info_row(ui, "支持范围", "文件、文件夹、磁盘", false);
            if let Some(exe) = &self.registry.exe {
                info_row(ui, "程序路径", &exe.display().to_string(), true);
            }
            info_row(ui, "配置存储", &format!(r"HKCU\{CONFIG_KEY}"), true);
            info_row(ui, "GitHub", GITHUB_URL, true);
            if ui
                .button("打开 GitHub")
                .outline()
                .icon(IconName::ExternalLink)
                .w_fill()
                .clicked()
            {
                open_url(GITHUB_URL);
            }
        });

        ui.text("使用 Rust + CPUI 构建").muted().text_sm();
    }
}

fn info_row(ui: &mut Ui<'_>, label: &str, value: &str, mono: bool) {
    ui.column().w_fill().gap(2).children(|ui| {
        ui.text(label).muted().text_sm();
        if mono {
            ui.text(value).mono().text_sm();
        } else {
            ui.text(value).text_sm();
        }
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();

    if let Some(pos) = args.iter().position(|arg| arg == "--copy") {
        let raw = args
            .get(pos + 1)
            .or_else(|| args.last().filter(|last| *last != "--copy"))
            .ok_or("缺少路径参数")?;
        let path = raw.trim_matches('"');
        let text = Registry::system().load_config().apply(path);
        if let Err(err) = copy_to_clipboard(&text) {
            show_error_box("CopyFullPath", &format!("复制路径到剪贴板失败：{err}"));
            return Err(err.into());
        }
        return Ok(());
    }

    let app = ManagerApp::default();
    let mut options = Options::new("CopyFullPath").size(440, 600);
    if let Some(icon) = app.icon.clone() {
        options = options.icon(icon);
    }
    cpui::run(options, app)?;
    Ok(())
}

#[cfg(test)]
mod tests;
