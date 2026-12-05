// 仅交叉编译到 Windows 时嵌入 exe 图标与版本信息。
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
    let tool = if target.contains("gnu") {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let status = Command::new(tool)
        .args(["app.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", obj.display());
        }
        _ => {
            println!("cargo:warning=windres 不可用，跳过 exe 图标");
        }
    }
}
