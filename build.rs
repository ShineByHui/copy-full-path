fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // 用图标内容哈希生成独立 ico 文件名：右键菜单注册表 Icon 指向它，
    // 图标变化时路径变化，绕开 Explorer 按路径缓存的旧菜单图标
    let icon_bytes = std::fs::read("assets/icon.ico").expect("failed to read assets/icon.ico");
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in &icon_bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    println!("cargo:rustc-env=ICON_FILE_NAME=CopyFullPath-{hash:016x}.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "CopyFullPath");
    res.set("FileDescription", "CopyFullPath - copy absolute path");
    res.compile().expect("failed to compile Windows resources");
}
