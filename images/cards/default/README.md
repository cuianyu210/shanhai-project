# 默认卡面素材

原创 SVG 界面素材；未使用下载素材或 AI 生成图片，无需额外贴图包。文字、数值、描述均为场景中的独立节点，没有烘焙进图片。

## 查看效果

打开 scenes/cards/card_preview.tscn，使用 1280 × 800 或更大的窗口运行当前场景（F6）。三张示例共用 card.tscn，在实例上分别覆盖边框、标题条和文字；没有脚本。

基础卡片保留以中心为原点的布局，主体尺寸为 300 × 422，费用珠向左上方突出。将卡片实例的原点放在期望的卡片中心。

## 后续替换资源

| 部件 | 节点（相对 CardContainer） | 属性 |
| --- | --- | --- |
| 插画 | PortraitCanvasGroup/Portrait | texture |
| 边框与说明区底板 | Frame | texture |
| 插画边线 | PortraitBorder | texture |
| 标题条 | TitleBanner | texture |
| 类型底牌 | TypePlaque | texture |
| 费用珠 | EnergyIcon | texture |
| 星级、附魔 | StarIcon、Enchantment、Enchantment/Icon | texture、visible |
| 不可用标记 | EnergyIcon/UnplayableEnergyIcon | texture、visible |
| 锁定标记 | Lock | texture、visible |
| 选中描边 | Highlight | texture、visible |

正文和数值分别在 TitleLabel、DescriptionLabel、TypePlaque/TypeLabel、EnergyIcon/EnergyLabel 中配置。保留了原有 unique_name_in_owner，便于后续脚本按节点名访问。

default_skin.cfg 按 shared / attack / skill / rare 列出资源路径，供后续资源管理读取；当前场景直接引用纹理，配置表不会自动驱动场景。当前没有实现运行时换皮、卡牌数据或交互逻辑。

## 图像规格

- 边框：600 × 844，二倍图；插画透明窗口为 x=50、y=86、宽500、高380。说明区底板与外框共用一张图片，换框时保持窗口和说明区位置。
- 默认插画：1000 × 760，约 25:19；是可替换的山形与剑纹默认图案。实际卡牌可直接换为独立 PNG / WebP 插画。
- 标题条：654 × 166，透明底；正文标题由 Label 绘制。
- 类型牌：180 × 74，支持 NinePatchRect 横向拉伸。
- 费用珠：128 × 128；星级、锁定、不可用、附魔图标独立。
- 普通卡默认隐藏 Highlight、AncientBanner、StarIcon、Enchantment 和状态标记；需要时显示相应节点。
- 默认主题位于 themes/cards/default_card_theme.tres；使用系统中文字体回退，不附带字体文件。不同系统的字形可能略有差异，正式发行可另行配置有授权的内置字体。

修改某一种卡牌外观时，在实例上覆盖 texture 或使用继承场景即可。若在运行时修改共享 Theme / Material 内部属性，需要先复制资源；只替换实例节点的 texture 不会改写其他卡牌节点。
