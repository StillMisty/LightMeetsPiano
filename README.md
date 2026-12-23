<div align="center">
    <img src="src-tauri/icons/icon.png" width="250" alt="logo">
</div>
<div align="center">

# LightMeetsPiano

[![Releases](https://img.shields.io/github/v/release/StillMisty/LightMeetsPiano?label=release)](https://github.com/StillMisty/LightMeetsPiano/releases)
[![License](https://img.shields.io/github/license/StillMisty/LightMeetsPiano)](LICENSE)

</div>

轻量级《光遇》自动弹琴工具，使用 Tauri 2 + Vue 3 + TypeScript + Rust 开发，通过模拟按键演奏 Sky Studio 琴谱。

## 功能特性

- **本机歌单（Windows 本地修改版）**  导入后自动保存琴谱，重启时载入上次选中的曲目并保持暂停。点「歌单」或按 `Ctrl + L` 可搜索、换谱或移除记录。点曲名只换谱，点左侧三角会在当前模式下直接弹奏或开始跟练。重复导入同一份谱会将它排到最前。移动原文件不影响使用，移除记录也会保留原文件。

- **游戏内跟练（Windows 本地修改版）**：点「跟练」后从原浮窗选择 TXT / JSON 琴谱。已有琴谱时会直接沿用。提示层只在游戏画面上绘制细线、星标和空心双框，跟练期间自动按键停用。
- **琴谱导入**：Windows 支持未加密的 Sky Studio TXT / JSON 琴谱及旧版加密 TXT 琴谱，自动读取曲名、作者和谱者；可通过按钮、`Ctrl + O` 或拖放文件导入。
- **悬浮播放**：Windows 提供透明悬浮窗，可拖动进度、切换 0.5×–1.5× 五档倍速和单曲循环，并可用图钉切换是否置顶。
- **窄条与托盘**：窗口可收成窄条；隐藏到托盘后，单击托盘图标即可恢复，右键菜单可显示主窗口、停止播放或退出。
- **全局控制**：Windows 下 `Ctrl + Alt + H` 隐藏或恢复窗口，`Ctrl + Alt + P` 播放或暂停。
- **焦点保护**：Windows 开始演奏时会尝试切到光遇窗口；游戏失去焦点时自动暂停并松开按键，避免误触。

## 在光遇里跟练

1. 点播放器标题栏的「跟练」，选择琴谱。已导入的琴谱会直接沿用。打开《光遇》的 15 键乐器后，提示会自动对准琴键并开始。等待时也能调整速度或点暂停。
2. 空心星标沿弧线跳向下一键，连按时在原键旁跳动。内外框重合时按键，多个框同时重合就一起按。提示层始终让鼠标操作穿过。
3. 跟练时，程序只在游戏或播放器位于前台时读取屏幕上游戏内容所在的矩形区域。这个区域内的遮挡也可能被读到。画面仅在本机内存中处理，不保存或上传。改变窗口尺寸时自动重新定位。收起琴键后会暂停，重新展开时接着练。独占全屏可能遮住提示层。
4. 上方进度条可拖回要练的段落。速度条在 0.25× 至 1.50× 之间调节，点倍速数字恢复原速。可切换循环、收成窄条或按 `Ctrl + Alt + H` 隐藏控制窗。切到其他应用时提示层隐藏、跟练暂停。
5. 点左上角返回原播放器。原播放器的「弹奏」仍会触发自动按键，手动跟练请使用「跟练」。

此功能由 LightMeetsPiano 在游戏窗口上方绘制。不会修改游戏文件、读取游戏内存或判定玩家按键。跟练时间线和定位测试可用 `pnpm test:practice` 运行。

## 下载与安装

前往 [Releases](https://github.com/StillMisty/LightMeetsPiano/releases) 下载最新版本。

### Windows

- 安装版：下载 `.exe` 或 `.msi` 安装包并运行。
- 便携版：下载 `LightMeetsPiano-Portable-v*.zip`，解压后直接运行其中的 `.exe`。

Windows 下需要以管理员身份运行，以便程序模拟键盘输入。

### Linux

- 下载 AppImage 或 deb 包安装，并以 `sudo` 权限运行。
- Arch 用户可通过 AUR 安装：

```bash
paru -S lightmeetspiano-bin
```

Linux 版使用基础播放界面，不提供 Windows 版的倍速、单曲循环、窄条、托盘和全局快捷键。

## 使用

### Windows 悬浮窗

1. 在游戏中打开乐器。
2. 点击「打开琴谱」、按 `Ctrl + O`，或把未加密的 Sky Studio TXT / JSON 文件（也支持旧版加密 TXT 琴谱）拖入窗口。
3. 点击「弹奏」或按 `Ctrl + Alt + P` 开始演奏。程序会尝试切换到光遇窗口；若未切换，请在 5 秒内切回游戏并松开组合键。
4. 游戏失去焦点时演奏会自动暂停并松开按键；切回游戏后可继续演奏。

- 拖动进度条或用 `←` / `→` 调整进度（每次 5 秒），`Home` / `End` 跳到开头或结尾。
- 点击标题栏的倍速按钮，可在 `0.5× / 0.75× / 1× / 1.25× / 1.5×` 之间循环切换；旁边的循环按钮开启或取消单曲循环。
- 点击标题栏左侧的信息按钮可查看曲目信息、本次已发送的按键次数和快捷键。
- 点击收起按钮可将窗口收成窄条，只保留曲名、进度条和基本控制；窄条与完整窗口都支持拖入琴谱。
- 点击减号隐藏到托盘，单击托盘图标恢复；右键托盘图标可显示主窗口、停止播放或退出。
- 单个文件不超过 8 MB，需包含 1 至 60,000 个音符，时长不超过 1 小时；支持 UTF-8 及带 BOM 的 UTF-16 LE / BE 编码。

#### 快捷键

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl + O` | 打开 / 更换琴谱 |
| `Ctrl + Alt + P` | 全局：播放 / 暂停（已导入琴谱时） |
| `Ctrl + Alt + H` | 全局：隐藏 / 恢复窗口 |
| `Space` | 播放 / 暂停（焦点不在按钮上时）；尚未导入琴谱时打开选谱窗口 |
| `←` / `→` | 后退 / 前进 5 秒（已导入琴谱时） |
| `Home` / `End` | 跳到开头 / 结尾（已导入琴谱时） |
| `Esc` | 关闭曲目信息面板，否则暂停 |

### Linux

点击「选择TXT谱」或拖入 `.txt` 琴谱，点击「播放」后手动切换到游戏窗口。播放中的按键会发送到当前前台窗口，请保持游戏在前台。

## 注意

- 程序涉及按键模拟，Windows 需以管理员身份运行，Linux 需使用 `sudo` 启动，介意勿用。
- Windows 支持自动激活光遇窗口，Linux 需要手动切换到游戏窗口。
- 支持未加密的 Sky Studio 格式，并兼容旧版（`keyVersion: 1`）加密 TXT 琴谱；其他加密格式请自行转换。
- 为避免版权争议，本项目不提供任何琴谱，请自行寻找。
- 若提示「未找到光遇窗口」，请先启动游戏并打开乐器；若提示 Windows 拒绝发送按键，请确认程序以管理员身份运行。

## 开发

### 环境要求

- Node.js 22+
- pnpm 11（仓库已通过 `packageManager` 固定版本）
- Rust stable，以及 [Tauri 2 的系统依赖](https://v2.tauri.app/start/prerequisites/)
- Linux 还需安装 `libinput-dev`；CI 中使用的依赖如下：

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libinput-dev
```

### 本地运行

```bash
git clone https://github.com/StillMisty/LightMeetsPiano
cd LightMeetsPiano
pnpm install
pnpm tauri dev
```

Windows 请在管理员终端中执行；Linux 使用 `sudo pnpm tauri dev`。

### 构建

```bash
pnpm tauri build
```

Windows 请在管理员终端中执行；Linux 使用 `sudo pnpm tauri build`。推送 `app-vX.Y.Z` 格式的标签后，GitHub Actions 会自动构建安装包、Windows 便携包并发布到 Releases 和 AUR。

### 测试

琴谱解析测试需要 Node.js 22.18+：

```bash
node --test tests/score.test.mjs
```

## 许可证

本项目基于 [Apache-2.0](LICENSE) 许可证开源。
