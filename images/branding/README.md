# 应用图标

`shanhai.png` 是 1024×1024 的图标原图：水墨「山海」二字为主体，笔锋融入异兽的角、爪、尾特征；背景以《山海经》的汤谷扶桑、神木与日轮衬托字标。

图标按用户确认的美术方向制作。高分辨率原图和多尺寸 ICO 均随项目保存；运行与导出不依赖在线生成服务。

- `project.godot` 的 `application/config/icon` 使用 PNG。
- `application/config/windows_native_icon` 和 Windows 导出预设使用 `shanhai.ico`。
- ICO 包含 16、24、32、48、64、128、256 像素图像；Godot 导出的 EXE 实际嵌入其中的 16、32、48、64、128、256 六档。

替换 PNG 后，使用安装了 Pillow 的 Python 执行：

```powershell
python tools/generate_app_icon.py
```

PNG、ICO 和 PNG 的 `.import` 文件均应随项目保存。生成器只负责本地格式转换，运行和导出游戏不需要图像 API 或 Pillow。

## 启动画面

「山海 Project」是当前项目代号。`shanhai_splash.png` 采用纯黑底，上排提取图标中的「山海」笔墨，下排为金色花体 `Project`，两行始终一起呈现。`project.godot` 的引擎启动图和 `scenes/branding/splash.tscn` 共用这张 1600×900 PNG。

制作时可用 `python tools/extract_splash.py` 从图标重建，依赖 NumPy、Pillow 和本机 French Script MT（FRSCRIPT.TTF）。英文在栅格化后加入回环和收锋，字体文件不随游戏分发。正式定名后可直接替换启动 PNG 并同步更新制作脚本。
