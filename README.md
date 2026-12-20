# 桌面贴图（DesktopSticker）

把参考图、课表或照片贴在 Windows 桌面上。图像可以拖动、缩放，也可以同时打开多张。贴图不强制置顶，鼠标移开后工具栏自动隐藏。

![桌面贴图的选图卡片](assets/welcome.png)

## 快速开始（Quick start）

[下载 Windows x64 便携版（Portable package）](https://github.com/alittleO/DesktopSticker/releases/download/v2.0.1/DesktopSticker-v2.0.1-win-x64.zip) · [发布说明（Release notes）](https://github.com/alittleO/DesktopSticker/releases/tag/v2.0.1)

在 64 位 Windows 10 或 Windows 11 上，把 `DesktopSticker.exe` 放在有写入权限的固定目录，双击即可使用。程序独立运行，无需安装 Python，不注册开机自启动。

| 操作（Action） | 用法（How to） |
| --- | --- |
| 选择图片 | 单击“选择图片”或把本地图片拖到卡片。一次拖入多张时，第一张替换当前贴图，其余图片各开一个窗口。一次最多处理 32 张。 |
| 移动与缩放 | 按住左键拖动，滚轮等比缩放。右键“调整宽度”可指定像素宽度。 |
| 工具栏（Toolbar） | 鼠标移到图片上，右上角从左到右依次为缩小、放大、新建贴图、更多操作。较小的图片可以直接用右键菜单。 |
| 更换或恢复大小 | 右键选择“更换图片”或“适应屏幕”。新图片默认使用适中的显示尺寸。 |
| 关闭与恢复 | 多张贴图时，“关闭此贴图”会从配置移除这一张。“退出桌面贴图”和关闭最后一个窗口会保留当前布局。再次运行可恢复。 |

支持 PNG、JPEG、BMP、GIF、TIFF 和 WebP。动图按静态画面显示。源图最多 4800 万像素，显示位图（Bitmap）最长边不超过 8192 像素，总像素不超过 16777216。实际尺寸还受原图比例影响。

## 本地数据（Local data）

同目录的 `config.json` 保存图片路径、窗口位置和尺寸，兼容旧版 Python 配置。移动原图后请右键重新选择。配置不随便携包分发，请勿公开包含个人路径的配置文件。

## 内存与运行方式（Memory and runtime）

程序使用 Rust 和 Windows 原生窗口（Win32），空闲时等待系统消息。每张贴图只保留显示尺寸的位图，像素缓冲区约占宽 × 高 × 4 字节。缩放时会重新读取原图，短时峰值取决于图片大小和编码。选图对话框（File picker）使用同一可执行文件的临时进程，选择或取消后退出。

## 从源代码构建（Build from source）

需要 Rust 稳定版的 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。在仓库根目录运行以下命令。

```powershell
cargo test --release --locked
cargo build --release --locked
```

生成的 `target\release\DesktopSticker.exe` 可以单独复制到目标目录。开发调试使用独立的配置文件，正式使用时请把程序放在原来 `config.json` 所在的目录。

## 许可（License）

© 2025–2026 alittleO。自 v2.0.1 起，本项目采用 [MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)。除第 2 条定义的排除方外，使用者可按许可条款使用、修改、分发和商用。再分发时须保留版权声明、许可声明和第 2 条限制。第三方依赖保留各自的许可。
