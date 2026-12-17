//! 界面文案：键就是中文原文，英文缺省时退回中文（与原 `ui/assets/app.js` 一致）。

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        if s == "en" {
            Lang::En
        } else {
            Lang::Zh
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    pub fn is_en(self) -> bool {
        self == Lang::En
    }
}

pub fn fill(s: &str, vars: &[(&str, &str)]) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

pub fn t(lang: Lang, zh: &str) -> String {
    if lang.is_en() {
        if let Some(v) = en(zh) {
            return v.to_string();
        }
    }
    zh.to_string()
}

pub fn tf(lang: Lang, zh: &str, vars: &[(&str, &str)]) -> String {
    // 少数需要看参数决定单复数的文案。
    if lang.is_en() {
        if zh == "{n} 项" {
            let n: u64 = vars
                .iter()
                .find(|(k, _)| *k == "n")
                .and_then(|(_, v)| v.parse().ok())
                .unwrap_or(0);
            return if n == 1 {
                "1 item".into()
            } else {
                format!("{n} items")
            };
        }
        if zh == "已共享 {n} 个文件，浏览器端「刚共享」可见" {
            let n: u64 = vars
                .iter()
                .find(|(k, _)| *k == "n")
                .and_then(|(_, v)| v.parse().ok())
                .unwrap_or(0);
            return if n == 1 {
                "Shared 1 file — see “Just shared” in the browser".into()
            } else {
                format!("Shared {n} files — see “Just shared” in the browser")
            };
        }
        if let Some(v) = en(zh) {
            return fill(v, vars);
        }
    }
    fill(zh, vars)
}

/// {n} 台设备 / n devices
pub fn devices(lang: Lang, n: usize) -> String {
    if lang.is_en() {
        if n == 1 {
            "1 device".into()
        } else {
            format!("{n} devices")
        }
    } else {
        format!("{n} 台设备")
    }
}

/// 服务端提示语
pub fn tm(lang: Lang, msg: &str) -> String {
    if !lang.is_en() {
        return msg.to_string();
    }
    if let Some(v) = en_msg(msg) {
        return v.to_string();
    }
    if let Some(v) = en(msg) {
        return v.to_string();
    }
    if let Some(rest) = msg.strip_prefix("操作失败：") {
        return format!("Operation failed: {rest}");
    }
    msg.to_string()
}

fn en(zh: &str) -> Option<&'static str> {
    Some(match zh {
        // 侧栏与窗口
        "连接" => "Connect",
        "传输" => "Transfers",
        "文字" => "Text",
        "共享" => "Shared",
        "设置" => "Settings",
        "关于" => "About",
        "局域网运行中" => "Running on LAN",
        "服务已停止" => "Service stopped",
        "0 台设备" => "0 devices",
        "0 台" => "0 devices",

        // 连接
        "同一 Wi-Fi、局域网或手机热点下的设备均可访问" => {
            "Devices on the same Wi-Fi, LAN, or phone hotspot can connect"
        }
        "停止服务" => "Stop service",
        "开启服务" => "Start service",
        "扫码连接" => "Scan to connect",
        "刷新二维码" => "Refresh QR code",
        "未检测到局域网地址" => "No LAN address detected",
        "连上 Wi-Fi 或网线后再刷新" => "Connect to Wi-Fi or Ethernet, then refresh",
        "扫描后自动验证" => "Verified automatically after scanning",
        "连上局域网后自动生成" => "Generated once a LAN is available",
        "未获取到局域网地址" => "No LAN address",
        "未连接网络" => "Not connected",
        "配对码" => "Pairing code",
        "扫码直连" => "Scanned link",
        "访问地址" => "Address",
        "刷新" => "Refresh",
        "复制" => "Copy",
        "未检测到局域网地址。请确认已连接 Wi-Fi 或网线后刷新。" => {
            "No LAN address detected. Make sure Wi-Fi or Ethernet is connected, then refresh."
        }
        "已连接" => "Connected",
        "还没有设备连接" => "No devices connected yet",
        "断开" => "Disconnect",
        "进行中" => "In progress",
        "全部记录" => "All transfers",
        "没有正在进行的传输" => "No transfers in progress",
        "其他设备暂时无法连接这台电脑。开启后二维码与配对码会重新生成。" => {
            "Other devices can’t reach this computer right now. Starting the service regenerates the QR code and pairing code."
        }

        // 传输
        "本次会话" => "This session",
        "本次会话 {v}" => "This session · {v}",
        "清除已完成" => "Clear completed",
        "发送文件" => "Send files",
        "吞吐" => "Throughput",
        "最近 60 秒 · MB/s" => "Last 60 seconds · MB/s",
        "发送" => "Send",
        "已发送" => "Sent",
        "已接收" => "Received",
        "暂无传输" => "No traffic yet",
        "0 项" => "0 items",
        "7 天" => "7 days",
        "版本 0.10.2 · 开源许可" => "Version 0.10.2 · Open-source licenses",
        "{v}：{msg}" => "{v}: {msg}",
        "记录" => "History",
        "全部" => "All",
        "已完成" => "Completed",
        "失败" => "Failed",
        "名称" => "Name",
        "设备" => "Device",
        "大小" => "Size",
        "用时" => "Duration",
        "状态" => "Status",
        "暂无记录" => "No records yet",
        "发送 · 暂存" => "Sending · Staged",
        "暂存 · {n} 天" => "Staged · {n} days",
        "已共享" => "Shared",
        "等待中" => "Waiting",
        "{n} 秒" => "{n} s",
        "{n} 毫秒" => "{n} ms",
        "<1 毫秒" => "<1 ms",
        "不到 1 分钟" => "under a minute",
        "{n} 分钟" => "{n} min",
        "{h} 小时 {m} 分" => "{h} h {m} min",
        "{h} 小时" => "{h} h",
        "刚刚" => "just now",
        "{n} 分钟前" => "{n} min ago",
        "{n} 小时前" => "{n} hr ago",
        "{n} 天前" => "{n} days ago",
        "今天" => "Today",
        "今天 {v}" => "Today {v}",

        // 文字
        "在设备之间发送纯文本" => "Send plain text between devices",
        "清空记录" => "Clear history",
        "输入文字" => "Type a message",
        "还没有发出内容" => "Nothing sent yet",
        "还没有收到内容" => "Nothing received yet",
        "删除" => "Delete",

        // 共享
        "浏览器端可见的目录，以及上传文件的保存位置" => {
            "Folders visible to browsers, and where uploads are saved"
        }
        "添加目录" => "Add folder",
        "共享目录" => "Shared folders",
        "浏览器端只列出这里添加的目录，其他位置不可见。可写目录允许上传、新建文件夹与删除。" => {
            "Browsers only see the folders added here; everything else stays hidden. Writable folders allow uploads, new folders and deletion."
        }
        "路径" => "Path",
        "权限" => "Access",
        "文件" => "Files",
        "修改时间" => "Modified",
        "还没有共享目录" => "No shared folders yet",
        "添加一个文件夹，浏览器端才能看到里面的内容。" => {
            "Add a folder so browsers can see what’s inside."
        }
        "{n} 个 · {v}" => "{n} folders · {v}",
        "{n} 个目录 · {m} 可写" => "{n} folders · {m} writable",
        "可写" => "Read/write",
        "只读" => "Read-only",
        "接收位置" => "Receive location",
        "打开" => "Open",
        "更改" => "Change",
        "浏览器上传的文件保存到这里。" => "Files uploaded from browsers are saved here.",
        "可用空间" => "Free space",
        "重名文件" => "Name conflicts",
        "完整性校验" => "Integrity check",
        "保留两者" => "Keep both",
        "保留两者（追加序号）" => "Keep both (add number)",
        "覆盖" => "Overwrite",
        "跳过" => "Skip",
        "关闭" => "Off",
        "浏览器端权限" => "Browser permissions",
        "对上述共享目录生效。" => "Applies to the shared folders above.",
        "上传到可写目录" => "Upload to writable folders",
        "删除文件" => "Delete files",
        "新建文件夹" => "Create folders",
        "单文件上限" => "Max file size",
        "不限" => "Unlimited",
        "发送暂存" => "Send staging",
        "打开目录" => "Open folder",
        "清空" => "Clear",
        "「发送文件」选中的文件暂存于此，浏览器端「刚共享」可见。" => {
            "Files picked with “Send files” are staged here and show up under “Just shared” in the browser."
        }
        "保留" => "Keep",
        "当前占用" => "In use",
        "上限" => "Limit",
        "过期" => "Expiry",
        "天" => "days",
        "{n} 天" => "{n} days",
        "自动清理" => "Auto-cleanup",

        // 设置
        "外观" => "Appearance",
        "主题" => "Theme",
        "语言" => "Language",
        "跟随系统" => "Follow system",
        "浅色" => "Light",
        "深色" => "Dark",
        "常规" => "General",
        "设备名称" => "Device name",
        "显示在连接页与浏览器端顶部，回车确认" => {
            "Shown on the Connect page and at the top of the web client; press Enter to confirm"
        }
        "启动时开启服务" => "Start service on launch",
        "服务状态" => "Service status",
        "关闭后其他设备无法连接，本机界面仍可用" => {
            "When off, other devices can’t connect; this window keeps working"
        }
        "关闭窗口后驻留托盘" => "Keep running in the tray after closing the window",
        "传输完成通知" => "Transfer notifications",
        "收发完成后在系统通知区提示文件名与来源设备" => {
            "Show a system notification with the file name and source device when a transfer finishes"
        }
        "网络" => "Network",
        "监听端口" => "Listening port",
        "端口范围 1024–65535，回车确认" => "Range 1024–65535, press Enter to confirm",
        "端口需在 1024–65535 之间" => "Port must be between 1024 and 65535",
        "本机地址" => "Local address",
        "端口被占用时自动选择空闲端口" => "Pick a free port automatically when busy",
        "安全" => "Security",
        "配对码有效期" => "Pairing code lifetime",
        "配对码错误上限" => "Wrong-code limit",
        "超限后当前配对码作废，需刷新" => {
            "The current pairing code is voided when exceeded; refresh to get a new one"
        }
        "空闲会话超时" => "Idle session timeout",
        "不超时" => "Never",
        "{n} 次" => "{n} tries",
        "全部会话" => "All sessions",
        "断开全部" => "Disconnect all",
        "存储" => "Storage",
        "数据目录" => "Data folder",
        "配置、传输历史与日志，位于程序目录内" => {
            "Config, transfer history and logs, inside the program folder"
        }
        "默认在程序目录内，可改到其他磁盘" => {
            "Inside the program folder by default; can be moved to another disk"
        }
        "暂存保留" => "Keep staging",
        "到期后删除，浏览器端不再显示" => {
            "Deleted when it expires; no longer shown to browsers"
        }
        "1 天" => "1 day",
        "3 天" => "3 days",
        "30 天" => "30 days",
        "永久" => "Forever",
        "暂存上限" => "Staging limit",
        "超出后删除最旧的文件" => "The oldest files are deleted when exceeded",
        "程序目录不可写时（例如安装在 Program Files），数据与暂存改用 %APPDATA%\\Relay。" => {
            "If the program folder is not writable (for example when installed in Program Files), data and staging move to %APPDATA%\\Relay."
        }
        "接收" => "Receiving",
        "传输后校验" => "Verify after transfer",
        "SHA-256，校验失败的文件会被丢弃" => "SHA-256; files that fail the check are discarded",
        "关于 Relay" => "About Relay",
        "版本 {v}" => "Version {v}",

        // 关于
        "平台" => "Platform",
        "构建目标" => "Build target",
        "运行时" => "Runtime",
        "许可" => "License",
        "开源组件" => "Open-source components",
        "字体" => "Fonts",
        "可变字重" => "Variable",
        "已按 GB2312 全集子集化，字形未改动。" => {
            "Subset to the full GB2312 range; glyphs unchanged."
        }

        // 提示语
        "请求失败" => "Request failed",
        "分片上传失败" => "Chunk upload failed",
        "网络中断" => "Network interrupted",
        "服务已开启" => "Service started",
        "配对码已刷新" => "Pairing code refreshed",
        "二维码已刷新，旧链接失效" => "QR code refreshed; old links no longer work",
        "访问地址已刷新" => "Address refreshed",
        "仍未检测到局域网地址" => "Still no LAN address detected",
        "还没有可用的访问地址" => "No address available yet",
        "地址已复制" => "Address copied",
        "复制失败" => "Copy failed",
        "已复制" => "Copied",
        "已断开" => "Disconnected",
        "已断开全部会话" => "All sessions disconnected",
        "已移除" => "Removed",
        "已清除记录" => "History cleared",
        "已清空文字记录" => "Messages cleared",
        "已清空发送暂存" => "Send staging cleared",
        "这条记录没有对应的本机文件" => "No local file for this record",
        "暂存位置已更新" => "Staging location updated",
        "端口改为 {n}，重启后生效" => "Port set to {n}; takes effect after restart",
        "已添加 {v}" => "Added {v}",
        "接收位置改为 {v}" => "Receive location set to {v}",
        "发送暂存改为 {v}" => "Send staging set to {v}",
        "无法连接本地服务" => "Cannot reach the local service",
        "取消" => "Cancel",
        "打开位置" => "Show in File Explorer",
        "移除" => "Remove",

        // 服务端消息
        "这台电脑" => "This computer",
        "浏览器" => "Browser",
        _ => return None,
    })
}

fn en_msg(msg: &str) -> Option<&'static str> {
    Some(match msg {
        "目录不存在" => "Folder not found",
        "该目录已添加" => "That folder is already shared",
        "未选择目录" => "No folder selected",
        "路径为空" => "Path is empty",
        "无法打开资源管理器" => "Could not open File Explorer",
        "需要先连接" => "Please connect first",
        "仅本机可操作" => "Only available on the host computer",
        "服务未开启" => "Service is off",
        "密钥不正确" => "Invalid key",
        "配对码不正确或已过期" => "Pairing code is wrong or has expired",
        "路径不合法" => "Invalid path",
        "共享目录不存在" => "Shared folder not found",
        "文件不存在" => "File not found",
        "不能下载目录" => "Cannot download a folder",
        "目录无法预览" => "Folder cannot be previewed",
        "文件过大，请下载后查看" => "File is too large — download it to view",
        "已关闭新建文件夹" => "Creating folders is disabled",
        "该目录为只读" => "This folder is read-only",
        "已关闭删除" => "Deleting is disabled",
        "不能删除目录本身" => "The folder itself cannot be deleted",
        "文件或目录不存在" => "File or folder not found",
        "没有访问权限" => "Permission denied",
        "同名文件或目录已存在" => "A file or folder with that name already exists",
        "内容为空" => "Content is empty",
        "文字过长" => "Text is too long",
        "超过单文件大小上限" => "Exceeds the per-file size limit",
        "同名文件已存在" => "A file with that name already exists",
        "上传任务不存在" => "Upload task not found",
        "文件不完整，请重试" => "Incomplete upload — please try again",
        "校验失败，文件已丢弃" => "Checksum failed — file discarded",
        _ => return None,
    })
}
