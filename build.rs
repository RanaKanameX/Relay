// 仅编译到 Windows 时嵌入 exe 图标与版本信息。
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=relay.ico");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("app.res.o");

    // msvc 目标在 Linux 上交叉编译时没有 windres；llvm-rc 输出同样能被 lld-link 接收。
    let attempts: Vec<Vec<String>> = if target.contains("gnu") {
        vec![vec![
            "x86_64-w64-mingw32-windres".into(),
            "app.rc".into(),
            "-O".into(),
            "coff".into(),
            "-o".into(),
            obj.display().to_string(),
        ]]
    } else {
        vec![
            vec![
                "llvm-rc".into(),
                "/C".into(),
                "65001".into(),
                "/FO".into(),
                obj.display().to_string(),
                "app.rc".into(),
            ],
            vec![
                "windres".into(),
                "app.rc".into(),
                "-O".into(),
                "coff".into(),
                "-o".into(),
                obj.display().to_string(),
            ],
        ]
    };

    for args in attempts {
        let mut cmd = Command::new(&args[0]);
        cmd.args(&args[1..]);
        if let Ok(status) = cmd.status() {
            if status.success() && obj.exists() {
                println!("cargo:rustc-link-arg={}", obj.display());
                return;
            }
        }
    }
    println!("cargo:warning=资源编译器不可用，跳过 exe 图标");
}
