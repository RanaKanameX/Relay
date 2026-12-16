//! 系统集成：选目录、在资源管理器中显示。

/// 弹出系统目录选择框，取消返回 None。
#[cfg(windows)]
pub fn pick_folder() -> Option<String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS};

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: windows::core::Result<IFileOpenDialog> =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL);
        let out = match dialog {
            Ok(d) => {
                let opts = FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
                let _ = d.SetOptions(opts);
                let shown = d.Show(HWND(std::ptr::null_mut())).is_ok();
                if shown {
                    let mut res = None;
                    if let Ok(item) = d.GetResult() {
                        if let Ok(pw) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                            if !pw.is_null() {
                                let s = pw.to_string().unwrap_or_default();
                                CoTaskMemFree(Some(pw.0 as *const _));
                                if !s.is_empty() {
                                    res = Some(s);
                                }
                            }
                        }
                    }
                    res
                } else {
                    None
                }
            }
            Err(_) => None,
        };
        if hr.is_ok() {
            CoUninitialize();
        }
        out
    }
}

#[cfg(not(windows))]
pub fn pick_folder() -> Option<String> {
    // 非 Windows 环境没有交付要求，返回空由界面提示手动输入路径。
    let _ = ();
    None
}

/// 多选文件。取消返回空。
#[cfg(windows)]
pub fn pick_files() -> Vec<String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH, FOS_ALLOWMULTISELECT,
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST,
    };

    let mut out = Vec::new();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: windows::core::Result<IFileOpenDialog> =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL);
        if let Ok(d) = dialog {
            let opts = FOS_ALLOWMULTISELECT
                | FOS_FORCEFILESYSTEM
                | FOS_FILEMUSTEXIST
                | FOS_PATHMUSTEXIST;
            let _ = d.SetOptions(opts);
            if d.Show(HWND(std::ptr::null_mut())).is_ok() {
                if let Ok(items) = d.GetResults() {
                    if let Ok(n) = items.GetCount() {
                        for i in 0..n {
                            if let Ok(item) = items.GetItemAt(i) {
                                if let Ok(pw) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                                    if !pw.is_null() {
                                        let s = pw.to_string().unwrap_or_default();
                                        CoTaskMemFree(Some(pw.0 as *const _));
                                        if !s.is_empty() {
                                            out.push(s);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if hr.is_ok() {
            CoUninitialize();
        }
    }
    out
}

#[cfg(not(windows))]
pub fn pick_files() -> Vec<String> {
    Vec::new()
}

/// 资源管理器「定位到文件」的参数。
///
/// 注意：explorer.exe 不按 `CommandLineToArgvW` 的约定解析命令行，它不认识 `\"` 这种转义。
/// 若把这段文本交给 `Command::arg`，std 会把内嵌的引号转义成 `\"`，命令行变成
/// `"/select,\"C:\path\file.txt\""`，explorer 解析失败后只会按默认位置开一个窗口
/// （即「打开文件管理器但不跳转」）。因此必须用 `raw_arg` 逐字传递。
#[cfg_attr(not(windows), allow(dead_code))]
fn select_arg(path: &str) -> String {
    format!("/select,\"{path}\"")
}

/// 在文件管理器中定位。目录不存在时先建出来，创建失败再退回父目录。
#[cfg(windows)]
pub fn reveal(path: &str) -> bool {
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    let p = Path::new(path);
    if !p.exists() && p.extension().is_none() {
        let _ = std::fs::create_dir_all(p);
    }
    if p.is_dir() {
        return std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .is_ok();
    }
    if p.exists() {
        return std::process::Command::new("explorer.exe")
            .raw_arg(select_arg(&p.to_string_lossy()))
            .spawn()
            .is_ok();
    }
    match p.parent() {
        Some(parent) if parent.exists() => std::process::Command::new("explorer.exe")
            .arg(parent)
            .spawn()
            .is_ok(),
        _ => false,
    }
}

#[cfg(not(windows))]
pub fn reveal(path: &str) -> bool {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .is_ok()
}

/// 开机自启：写入当前用户的启动项。
#[cfg(windows)]
pub fn set_autostart(enable: bool) {
    use std::process::Command;
    if !enable {
        let _ = Command::new("reg")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Relay",
                "/f",
            ])
            .output();
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Relay",
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\"", exe.display()),
                "/f",
            ])
            .output();
    }
}

#[cfg(not(windows))]
pub fn set_autostart(_enable: bool) {}

#[cfg(test)]
mod tests {
    use super::select_arg;

    #[test]
    fn select_arg_keeps_quotes_unescaped() {
        let s = select_arg(r"C:\Users\me\我的 文件.txt");
        assert_eq!(s, "/select,\"C:\\Users\\me\\我的 文件.txt\"");
        // explorer 不认 \" 这种转义，出现即说明又交回 std 去编码了。
        assert!(!s.contains("\\\""), "引号不能带反斜杠转义: {s}");
        assert!(s.starts_with("/select,\"") && s.ends_with('"'));
    }

    #[test]
    fn select_arg_handles_non_ascii_and_spaces() {
        let s = select_arg(r"E:\共享 目录\报告 (1).pdf");
        assert_eq!(s, "/select,\"E:\\共享 目录\\报告 (1).pdf\"");
    }
}
