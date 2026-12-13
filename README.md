<div align="center">
    <img src="src-tauri/icons/icon.png" width="250" alt="logo">
</div>
<div align="center">

# LightMeetsPiano

</div>
轻量级光遇自动弹琴脚本，纯按键模拟，使用 Tauri + Vue3 + TypeScript + Rust 开发。

## 使用

支持直接导入 Sky Studio 导出的 TXT 谱，直接将其导入并将屏幕焦点切换到游戏窗口即可开始演奏。

### Windows 悬浮窗

打开游戏中的乐器后，点击「打开琴谱」、按 Ctrl + O 或拖入未加密的 Sky Studio TXT / JSON 文件。点击播放后，程序会尝试切到光遇窗口。若未切换，请在 5 秒内切回游戏并松开组合键。游戏失去焦点时会暂停并松开按键。

- 波形由音符密度、和弦与音高估算。蓝点表示推测的高潮，菱形表示律动点。点击「高潮」可提前 1.6 秒定位。右击波形手动标记，再次右击该位置可取消。
- 拖动波形或用左右方向键调整进度。前后跳转按钮可定位到相邻标记，支持 0.5 到 1.5 倍速和单曲循环。
- 点击标题栏的收起按钮切换窄条。减号隐藏到托盘，单击托盘图标可恢复。全局快捷键 Ctrl + Alt + H 隐藏或恢复窗口，Ctrl + Alt + P 播放或暂停。
- 单个文件最多 8 MB、60,000 个音符，时长不超过 1 小时。

## 下载

前往 [Releases](https://github.com/StillMisty/LightMeetsPiano/releases) 下载最新版本

- windows 用户
  1. 下载 exe 或 msi 安装包，点击授权下载
  2. 便携包，下载 Portable 的 zip 文件，解压后可直接运行
- Linux 用户可下载 AppImage 或 deb 包安装，运行请使用 sudo 权限运行
- Arch 用户可通过 AUR 直接安装

```bash
paru -S lightmeetspiano-bin
```

## 开发

```bash
git clone https://github.com/StillMisty/LightMeetsPiano
cd LightMeetsPiano
# 安装依赖
pnpm i
# 启动
sudo pnpm tauri dev
# 打包
sudo pnpm tauri build
```

## 注意

- 因为涉及到按键模拟，所以不管是Windows还是Linux都需要以管理员权限运行，介意勿用
- 仅支持在Windows环境下播放音乐自动激活游戏窗口，Linux环境下需要手动切换到游戏窗口
- TXT 谱仅支持 Sky Studio 导出的未加密格式，其他格式请自行转换
- 为避免版权争议，该项目不提供任何谱子，请自行寻找
