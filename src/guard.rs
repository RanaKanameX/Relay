//! 路径白名单：所有文件访问都必须落在某个共享目录内。

use std::path::{Component, Path, PathBuf};

/// 把前端传来的相对路径拆成安全的分段。
/// 拒绝 `..`、绝对路径、盘符、UNC 与空段穿透。
pub fn segments(rel: &str) -> Option<Vec<String>> {
    let normalized = rel.replace('\\', "/");
    let mut out = Vec::new();
    for part in normalized.split('/') {
        let p = part.trim();
        if p.is_empty() || p == "." {
            continue;
        }
        if p == ".." {
            return None;
        }
        // 控制字符与 Windows 非法字符
        if p.chars().any(|c| c.is_control()) {
            return None;
        }
        if p.contains(':') || p.contains('*') || p.contains('?') || p.contains('"') || p.contains('<')
            || p.contains('>') || p.contains('|')
        {
            return None;
        }
        // 结尾的点或空格在 Windows 上会被截断，可能造成绕过
        if p.ends_with('.') || p.ends_with(' ') {
            return None;
        }
        out.push(p.to_string());
    }
    Some(out)
}

/// 在 root 下拼接相对路径，同时确认最终路径没有跑出 root。
pub fn resolve(root: &Path, rel: &str) -> Option<PathBuf> {
    let segs = segments(rel)?;
    let mut p = root.to_path_buf();
    for s in &segs {
        p.push(s);
    }
    if !inside(root, &p) {
        return None;
    }
    Some(p)
}

/// 目标可能尚不存在，因此逐个向上找到最近的已存在祖先做规范化比较。
pub fn inside(root: &Path, target: &Path) -> bool {
    let root_real = root.canonicalize().unwrap_or_else(|_| strip_verbatim(root));
    let mut probe = target.to_path_buf();
    loop {
        if let Ok(real) = probe.canonicalize() {
            return real.starts_with(&root_real);
        }
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => return false,
        }
    }
}

fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    PathBuf::from(s.trim_start_matches(r"\\?\").to_string())
}

/// 仅供展示：把绝对路径里的共享根换成可读前缀。
pub fn display_rel(root: &Path, full: &Path) -> String {
    match full.strip_prefix(root) {
        Ok(r) => r
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => full.to_string_lossy().to_string(),
    }
}

/// 文件名净化：去掉路径分隔符与前导点，保留原扩展名。
pub fn sanitize_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "未命名".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_traversal() {
        assert!(segments("../etc/passwd").is_none());
        assert!(segments("a/../../b").is_none());
        assert!(segments("C:/Windows").is_none());
        assert!(segments("a\\..\\b").is_none());
        assert!(segments("normal/folder/file.txt").is_some());
    }

    #[test]
    fn keeps_unicode() {
        let s = segments("照片/2026 春/山脊.jpg").unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[2], "山脊.jpg");
    }
}
