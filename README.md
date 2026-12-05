<p align="center">
  <img src="docs/logo.png" width="112" height="112" alt="Relay">
</p>

<h1 align="center">Relay</h1>

<p align="center">局域网文件与文字传输工具</p>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-0.9.11-C15F3C?style=flat-square">&nbsp;
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4?style=flat-square&logo=windows11&logoColor=white">&nbsp;
  <img alt="rust" src="https://img.shields.io/badge/rust-1.75%2B-000000?style=flat-square&logo=rust&logoColor=white">&nbsp;
  <img alt="license" src="https://img.shields.io/badge/license-MIT-3D7A52?style=flat-square">
</p>

<p align="center"><sub>Windows 上运行本地服务，手机、平板与其他电脑通过浏览器接入。<br>不联外网、不注册账号，文件不经过任何服务器。</sub></p>

---

## 特性

| 能力 | 说明 |
|---|---|
| **扫码连接** | 二维码内嵌 32 字节密钥，扫码即完成认证 |
| **配对码** | 6 位数字，5 分钟有效，用一次或连错 5 次后作废 |
| **大文件传输** | 8 MB 分片上传，支持断点续传，落盘前校验 SHA-256 |
| **目录白名单** | 仅开放手动添加的目录，越权路径由服务端拦截 |
| **文字直传** | 双向发送纯文本 |
| **服务开关** | 可暂停对外服务，本机界面不受影响，恢复后地址不变 |
| **托盘常驻** | 关闭窗口后驻留托盘，传输完成发送系统通知 |
| **绿色运行** | 配置、数据与暂存均在 exe 同级目录，删除目录即完成卸载 |

界面为自绘无边框窗口，提供跟随系统、浅色、深色三档主题。字体与图标全部内置，运行时不联网；中文字体为 6871 码位子集，界面文案与用户输入均不会回退到系统字体。

## 快速开始

1. 从 Releases 页面下载 `Relay-0.9.11-win64.zip`，解压后运行 `Relay.exe`（请勿在压缩包内直接双击）。
2. 首次运行时 Windows 会请求防火墙权限，须勾选「专用网络」并允许，否则其他设备无法连接。
3. 手机连接同一 Wi-Fi，扫描窗口中的二维码；或在浏览器中打开窗口显示的地址并输入配对码。

> 系统要求 Windows 10 1803 及以上。窗口由 Edge WebView2 Runtime 渲染；若系统缺少该运行时，程序改用系统浏览器打开同一地址，功能不受影响。

## 使用

**连接**：首页显示二维码、配对码、访问地址与已连接设备，右上角按钮用于启停服务。地址每 10 秒重新探测，切换网络后自动刷新，也可手动刷新。

**传输**：本机选择的文件先暂存至 `outbox\`，浏览器端在「刚共享」中读取；浏览器上传的文件保存至「接收位置」，默认为 exe 同级的 `Download\`。记录页显示文件名、设备、大小与耗时，并提供「打开位置」。

**共享**：添加目录后可设为只读或可写。未添加的目录对浏览器端不可见，即使已知路径也无法访问。上传、删除、新建文件夹三项权限可分别开关。

**文字**：双向发送纯文本，Ctrl + Enter 快捷发送，历史记录可复制与清空。

**设置**：设备名、端口、开机自启、托盘、通知、空闲断开、保留天数与容量上限等。

## 构建

要求 Rust 1.75 或更高版本。仓库内 `.cargo/config.toml` 已配置 rsproxy 镜像。

Windows 原生构建（推荐，产物为单文件 exe）：

```bash
cargo build --release
```

使用 MSVC 工具链时 WebView2 加载器为静态链接，`target\release\relay.exe` 可直接运行。

Linux 交叉编译：

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

产物位于 `target/x86_64-pc-windows-gnu/release/relay.exe`。GNU 工具链下加载器为动态加载，需将构建目录中 `webview2-com-sys-*/x64/WebView2Loader.dll` 复制到 exe 同级目录，否则程序无法启动。

前端资源通过 `rust-embed` 编入 exe，修改 `ui/` 下的文件后需重新编译。

## 目录

```
src/
  main.rs       进程入口：tokio 服务线程与界面线程
  config.rs     配置读写，数据、接收与暂存目录选址
  state.rs      共享状态：配置、会话、配对码、上传任务、事件总线
  auth.rs       密钥校验与配对码生命周期
  guard.rs      相对路径规范化与目录逃逸校验
  server.rs     路由装配、静态资源、端口监听、离线门控
  gui.rs        无边框窗口、托盘与窗口控制
  dialog.rs     系统文件与文件夹对话框、资源管理器定位
  notify.rs     托盘气泡通知
  routes/       HTTP 接口：auth files upload admin text events
ui/            编入 exe 的前端资源
  index.html    桌面端界面
  mobile.html   浏览器接入端界面
  assets/       样式与脚本
  assets/fonts/ 内置字体（OFL）与子集
docs/           README 使用的 Logo
build.rs        将图标与版本信息编入 exe
app.rc          Windows 资源脚本
tools/          字体子集化脚本
```

## 实现要点

**架构**：`wry` 与 `tao` 实现窗口及 WebView2 宿主，`axum` 在独立 tokio 线程中监听端口。界面即普通网页，浏览器端与桌面端共用同一套接口。

**认证**：密钥经 URL Fragment 传递（不进入服务端日志与 Referer），换取 `HttpOnly; SameSite=Lax` Cookie。配对码独立于密钥，按有效期与错误次数双重失效。

**上传**：`PUT /api/upload/{id}?off=<偏移>`，偏移与服务端记录不一致时返回 409 及真实偏移，客户端据此续传；分片收齐后校验 SHA-256 再落盘。

**路径安全**：浏览器仅提交相对路径，服务端归一化 `..` 后与共享目录逐一比对，越界请求一律返回 400，不依赖前端校验。

**服务开关**：停止服务时不释放端口，由中间件拦截：本机请求放行，远端接口返回 503、页面返回提示页。恢复后地址不变，无需处理端口重绑。

**通知**：使用托盘图标的 `NIF_INFO` 气泡（`Shell_NotifyIcon`），绿色版程序无需注册 AppUserModelID 即可在 Windows 10/11 通知中心显示；连续通知覆盖同一条，避免批量传输刷屏。

**数据位置**：exe 同级创建 `data\`、`outbox\`、`Download\`；目录不可写时（例如安装于 Program Files）回退至 `%APPDATA%\Relay` 与系统「下载」文件夹。

## 常见问题

**手机无法打开地址**：确认处于同一网段；检查 Windows 防火墙是否放行「专用网络」；部分路由器启用 AP 隔离，无线设备之间互不可见。

**地址显示「未获取到局域网地址」**：本机无可用网卡，或仅有虚拟网卡（VPN、虚拟机）。接入 Wi-Fi 或网线后点击「刷新」，或等待 10 秒自动重试。

**停止服务后端口仍在监听**：属预期行为，仅拒绝外部请求而不释放端口，恢复后地址不变。

**杀毒软件报警**：无数字签名的 exe 易被启发式规则误判，可加入白名单。程序不联网、不写注册表、不安装服务。

**收不到系统通知**：确认「设置 → 收发完成通知」已开启，并检查系统「专注助手 / 勿扰模式」。

## 许可

程序本体遵循 [MIT](LICENSE)。

- **字体**：Space Grotesk、Lora、JetBrains Mono、Noto Sans SC、Noto Serif SC，均为 SIL OFL 1.1，可免费商用并嵌入分发。中文字体已子集化（GB2312 全集、界面用字与常用标点，共 6871 码位），字形轮廓未作修改；超出范围的汉字可运行 `tools/subset-fonts.py` 重新生成。
- **图标**：Lucide 0.468，ISC 许可。
- **Rust 依赖**：188 个 crate（含传递依赖），许可为 MIT、Apache-2.0、BSD-2/3-Clause、Zlib、Unicode-3.0、CC0 等宽松条款，无 GPL/AGPL 或非商用条款；其中 `option-ext` 为 MPL-2.0（文件级 copyleft），未修改其源码，静态链接分发符合要求。
- **WebView2Loader.dll**：微软 WebView2 SDK 的可分发组件，非开源，按 SDK 许可原样随包分发，未作修改；WebView2 Runtime 本身不随包分发，由系统提供。

完整声明见 `ui/assets/fonts/NOTICE.md`；Windows 发布包内附 `LICENSES.txt`，包含 MIT 与 Apache-2.0 全文、字体与图标许可声明，以及 188 个依赖的许可分布。
