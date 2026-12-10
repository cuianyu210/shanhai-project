# 汤谷扶桑 · 主场景与背景

## 启动

**按 F5 启动 `Main.tscn`**，显示汤谷扶桑战场、双方站位参照、HUD 与手牌示意。默认窗口 1280 × 720，可调整窗口大小；雾气、浮尘和日轮色温动画保留。完整场景层级、接入节点和当前验证见 [主战斗场景说明](../combat/README.md)。

`Main` 使用项目自有 Rust 类型 `ShanhaiProject`，运行时接入狰的二十张卡组、三阶段扶桑金乌、Sprite 动画、粒子及结束过场。参考目录不作为运行或构建依赖。当前运行与验证方式见 [战斗 Demo 说明](../combat/README.md)。下方历史验证记录保持为当时场景状态，不代表当前验收。

## 容器组织

背景位于主战斗场景的以下分支：

```text
Main (ShanhaiProject，已有 Rust 类型)
└─ StageLayer (CanvasLayer，layer = 0)
   └─ CombatRoom (Control，铺满窗口)
      ├─ CombatSceneContainer (Control，居中的 1600 × 900 战场)
      │  ├─ BgContainer (Control，中心锚点)
      │  │  └─ Background (tanggu_fusang.tscn，偏移 -800, -550)
      │  ├─ BackCombatVfxContainer (空，铺满战场画布)
      │  ├─ AllyContainer (中心偏移 -320, +200)
      │  └─ EnemyContainer (中心偏移 +320, +200)
      ├─ CombatVfxContainer
      ├─ RadialBlur
      ├─ CombatUi
      ├─ ProceedButton
      └─ WaitingForOtherPlayers
```

`StageLayer` 让 Control 的锚点相对视口计算，避免 Node2D 类型的 Rust 根节点没有矩形尺寸时导致容器尺寸为零。背景与双方站位共同置于战场画布内，HUD 作为同级节点独立布局。

Main 中背景与站位均上移 100：双方脚底设计坐标为 (480, 650) 与 (1120, 650)，与背景地面顶边对齐。背景资源自身的 `ground_surface_y = 750` 保持不变。前景植物与浮尘在 Main 中分别使用 z_index 25、26，位于角色层上方；独立背景场景不受这些实例覆盖影响。

## 自适应

`project.godot` 使用 1600 × 900 设计视口，`canvas_items` 等比缩放及 `expand` 宽高比策略。宽窗口显示更多左右景物，较高的窗口显示更多上下区域。固定尺寸的战场画布随窗口居中，背景和站位保持相对位置；UI 则铺满扩展后的视口。

背景资源已扩展到 x = −640–2240、y = −360–1260，以覆盖常见横屏比例。已实际验证 16:9、16:10、4:3、21:9 均无露底、拉伸或地面断缝。这是有限画幅的横屏场景，竖屏、极端超宽屏和大幅移动镜头需要进一步扩图。

背景本体保留原生 Parallax2D：水平倍率从远景 0.06 到前景 1.12，垂直倍率统一为 1，保持水面、岸边和地面的纵向关系。Main 通过窗口锚点保持静止构图，没有自动运镜。需要查看相机视差时，打开 `tanggu_fusang_preview.tscn` 按 F6；该独立预览使用原生 Camera2D 和 AnimationPlayer 进行 24 秒缓慢往返。

## 典故与美术依据

选取《山海经·海外东经》的汤谷扶桑：

> 汤谷上有扶桑，十日所浴，在黑齿北。居水中，有大木，九日居下枝，一日居上枝。

扶桑巨木、水面和十个日轮对应典故中的大木、浴日与枝上栖日。`UpperSun` 位于上枝，`LowerSun01` 至 `LowerSun09` 位于较低枝条。没有另加天空太阳。

青绿远山、赭金枝叶、金色树纹、晨雾、岩岸与平整地面属于此次美术设计，并非原文逐项记载。主要亮色集中在右侧扶桑，中左部降低细节密度，为横版对局主体留出空间。

所有美术资源位于 `images/backgrounds/tanggu/`，以可编辑 SVG 保存。分层包括天空、远山、水面、扶桑与十日、薄雾、岸石、地面、前景植物和少量浮尘。光照使用纹理中的天光、日晕、边缘光和水面反光；动画由背景内的 `AmbientAnimation` 驱动。

## 历史验证：2026-12-02

以下记录对应加入战斗 UI、上移战场之前的背景版本。2026-12-02，使用本机 Godot 4.7.2 stable mono、项目默认 D3D12 / Forward+，从项目主入口启动并输出截图：

| 窗口尺寸 | 比例 | 截图 |
| --- | --- | --- |
| 1280 × 720 | 16:9 | `output/backgrounds/main_16_9.png` |
| 1280 × 800 | 16:10 | `output/backgrounds/main_16_10.png` |
| 1200 × 900 | 4:3 | `output/backgrounds/main_4_3.png` |
| 1680 × 720 | 21:9 | `output/backgrounds/main_21_9.png` |

确认已有 Rust 节点成功初始化；主场景没有场景解析、纹理加载或动画轨道错误。受限执行环境会提示无法读取系统根证书，未阻止离线场景运行或渲染。运行日志与截图保存在 `output/backgrounds/`，该目录通过 `.gdignore` 排除导入。

2026-12-03 的主战斗场景已重新验证上述四种窗口比例，结果与截图记录在 [主战斗场景说明](../combat/README.md#验证)。
