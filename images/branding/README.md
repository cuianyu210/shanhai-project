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
