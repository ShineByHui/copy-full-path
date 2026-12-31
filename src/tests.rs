use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use cpui_test::{Harness, Role, Setup};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};

use super::*;

struct TestRegistry {
    registry: Registry,
    root: String,
}

impl TestRegistry {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = format!(
            r"Software\CopyFullPathTest_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&root);
        let registry = Registry {
            classes_key: format!(r"{root}\Classes"),
            config_key: root.clone(),
            exe: Some(PathBuf::from(r"C:\Tools\CopyFullPath.exe")),
        };
        Self { registry, root }
    }
}

impl Drop for TestRegistry {
    fn drop(&mut self) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.root);
    }
}

fn reg_value(path: &str, name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(path)
        .ok()?
        .get_value::<String, _>(name)
        .ok()
}

fn harness(registry: &Registry) -> Harness<ManagerApp> {
    Harness::with(
        Setup::new().size(440, 600),
        ManagerApp::new(registry.clone()),
    )
}

#[test]
fn config_apply_combinations() {
    let backslash = CopyConfig {
        separator: Separator::Backslash,
        quoted: false,
    };
    let forward = CopyConfig {
        separator: Separator::ForwardSlash,
        quoted: false,
    };
    let quoted = |separator| CopyConfig {
        separator,
        quoted: true,
    };

    assert_eq!(
        backslash.apply("C:/Users/demo/file.txt"),
        r"C:\Users\demo\file.txt"
    );
    assert_eq!(
        forward.apply(r"C:\Users\demo\file.txt"),
        "C:/Users/demo/file.txt"
    );
    assert_eq!(
        quoted(Separator::Backslash).apply("C:/Users/demo/file.txt"),
        r#""C:\Users\demo\file.txt""#
    );
    assert_eq!(
        quoted(Separator::ForwardSlash).apply(r"C:\Users\demo\file.txt"),
        r#""C:/Users/demo/file.txt""#
    );
    assert_eq!(
        backslash.apply(r"C:\mixed/path\file.txt"),
        r"C:\mixed\path\file.txt"
    );
}

#[test]
fn config_persists_and_migrates_legacy_quoted() {
    let test = TestRegistry::new();
    let registry = &test.registry;

    assert_eq!(registry.load_config(), CopyConfig::default());

    let config = CopyConfig {
        separator: Separator::ForwardSlash,
        quoted: true,
    };
    registry.save_config(config).unwrap();
    assert_eq!(registry.load_config(), config);

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(&registry.config_key, KEY_WRITE)
        .unwrap();
    key.delete_value(QUOTE_VALUE).ok();
    key.set_value(FORMAT_VALUE, &"quoted").unwrap();
    assert_eq!(
        registry.load_config(),
        CopyConfig {
            separator: Separator::Backslash,
            quoted: true,
        }
    );
}

#[test]
fn install_state_lifecycle() {
    let test = TestRegistry::new();
    let registry = &test.registry;

    assert_eq!(registry.install_state(), InstallState::Missing);

    registry.install().unwrap();
    assert_eq!(registry.install_state(), InstallState::Installed);
    for scope in SCOPES {
        let base = registry.menu_key(scope);
        assert_eq!(reg_value(&base, "").as_deref(), Some(MENU_LABEL));
        assert_eq!(
            reg_value(&base, "Icon").as_deref(),
            Some(r#""C:\Tools\CopyFullPath.exe",0"#)
        );
        assert_eq!(
            reg_value(&format!(r"{base}\command"), "").as_deref(),
            Some(r#""C:\Tools\CopyFullPath.exe" --copy "%1""#)
        );
    }

    let drive = registry.menu_key("Drive");
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(format!(r"{drive}\command"), KEY_WRITE)
        .unwrap()
        .set_value("", &r#""C:\Old\CopyFullPath.exe" --copy "%1""#)
        .unwrap();
    assert_eq!(registry.install_state(), InstallState::Stale);

    registry.install().unwrap();
    assert_eq!(registry.install_state(), InstallState::Installed);

    RegKey::predef(HKEY_CURRENT_USER)
        .delete_subkey_all(registry.menu_key("Directory"))
        .unwrap();
    assert_eq!(registry.install_state(), InstallState::Stale);

    registry.uninstall().unwrap();
    assert_eq!(registry.install_state(), InstallState::Missing);
    registry.uninstall().unwrap();
    assert_eq!(registry.install_state(), InstallState::Missing);
}

#[test]
fn install_prefers_bundled_icon_file() {
    let test = TestRegistry::new();
    let dir = std::env::temp_dir().join(format!(
        "copy_full_path_icon_test_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("CopyFullPath.exe");
    let ico = dir.join(ICON_FILE_NAME);
    std::fs::write(&exe, b"").unwrap();
    std::fs::write(&ico, b"").unwrap();

    let registry = Registry {
        classes_key: test.registry.classes_key.clone(),
        config_key: test.registry.config_key.clone(),
        exe: Some(exe),
    };
    registry.install().unwrap();
    let base = registry.menu_key("Drive");
    let expected_icon = format!("\"{}\"", ico.display());
    assert_eq!(
        reg_value(&base, "Icon").as_deref(),
        Some(expected_icon.as_str())
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn ui_install_and_uninstall_flow() {
    let test = TestRegistry::new();
    let mut harness = harness(&test.registry);

    assert_eq!(harness.app.state, InstallState::Missing);
    assert!(harness.find(Role::Label, "未安装").is_some());
    assert!(harness.find(Role::Button, "卸载").is_some());

    harness.click(Role::Button, "安装到右键菜单");
    assert_eq!(harness.app.state, InstallState::Installed);
    assert_eq!(test.registry.install_state(), InstallState::Installed);
    assert!(harness.find(Role::Label, "已启用").is_some());
    assert!(harness.find(Role::Button, "重新安装").is_some());

    harness.click(Role::Button, "卸载");
    assert_eq!(harness.app.state, InstallState::Missing);
    assert_eq!(test.registry.install_state(), InstallState::Missing);
    assert!(harness.find(Role::Label, "未安装").is_some());
}

#[test]
fn ui_format_controls_save_config_and_update_preview() {
    let test = TestRegistry::new();
    let mut harness = harness(&test.registry);

    assert!(harness.find(Role::Label, r"C:\Users\demo\file.txt").is_some());

    harness.click(Role::RadioButton, r"正斜杠 C:/foo");
    assert_eq!(
        harness.app.config,
        CopyConfig {
            separator: Separator::ForwardSlash,
            quoted: false,
        }
    );
    assert_eq!(test.registry.load_config(), harness.app.config);
    assert!(harness.find(Role::Label, "C:/Users/demo/file.txt").is_some());

    harness.click(Role::Switch, "带双引号");
    assert_eq!(
        harness.app.config,
        CopyConfig {
            separator: Separator::ForwardSlash,
            quoted: true,
        }
    );
    assert_eq!(test.registry.load_config(), harness.app.config);
    assert!(harness
        .find(Role::Label, r#""C:/Users/demo/file.txt""#)
        .is_some());

    harness.click(Role::Switch, "带双引号");
    assert!(!harness.app.config.quoted);
    assert_eq!(test.registry.load_config().quoted, false);
}

#[test]
fn ui_about_page_shows_app_info() {
    let test = TestRegistry::new();
    let mut harness = harness(&test.registry);

    harness.click(Role::Tab, "关于");
    assert!(harness
        .find(
            Role::Label,
            &format!("版本 {}", env!("CARGO_PKG_VERSION"))
        )
        .is_some());
    assert!(harness
        .find(Role::Label, r"C:\Tools\CopyFullPath.exe")
        .is_some());
    assert!(harness.find(Role::Label, r"HKCU\Software\CopyFullPath").is_some());
    assert!(harness.find(Role::Label, GITHUB_URL).is_some());
    assert!(harness.find(Role::Button, "打开 GitHub").is_some());
    assert!(harness.find(Role::Button, "卸载").is_none());

    harness.click(Role::Tab, "设置");
    assert!(harness.find(Role::Button, "卸载").is_some());
    assert!(harness.find(Role::Label, "复制格式").is_some());
}
