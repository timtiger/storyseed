# 用 draw_scene 按关系画图

在已有画布上调用 `draw_scene`。把示例中的 `cmp_001` 换成 `create_composition` 返回的 ID。
免费版可用。每次调用提交一组物体，自动等比缩放、居中，画到当前图层。

## 给小模型的简短提示

> 先调用 draw_scene。把所有物体放进同一个 objects 数组。第一个物体写形状和相对大小，后面只写与前一个物体的关系。上方用 above，下方用 below，左右用 left_of 和 right_of。不要算像素。画立体积木时第一个形状用 box。需要参考其他物体时给它起 id，在新物体的 target 中填这个 id。

## 画线稿和排线

同一份构图可用三种画法。默认的 `fill` 使用物体颜色填色。`ink` 画可见轮廓，`hatch` 在轮廓内加斜排线。排线是固定方向的装饰性明暗。后两种模式只绘制线条，底图透过空白区域可见。工具只裁掉同一次调用中被遮挡的线段。

```json
{
  "composition_id": "cmp_001",
  "style": "ink",
  "objects": [
    {"shape":"rect","width":4,"height":2},
    {"shape":"triangle","width":5,"height":1.8,"relation":"above"},
    {"shape":"rect","width":1,"height":1.5,"target":"item1","relation":"center","dy":-0.25}
  ]
}
```

二维场景先放远景，最后放前景。用 `ink_color` 统一指定线色，默认为 `#243044`。`line_width` 可设置为 0.5 到 32 像素。默认根据画布短边调整。要叠加底色与线稿，可先用 `fill`，再把相同物体用 `ink` 画到新图层。

[山间小屋的完整参数](examples/cabin.json) 使用 840 × 480 画布和 `#FFFBF1` 底色。只改 `style` 即可切换画法。

![山间小屋排线示例](examples/cabin.png)

## 在底座上放一个球形标记

```json
{
  "composition_id": "cmp_001",
  "objects": [
    {"shape": "rect", "width": 4, "height": 1},
    {"shape": "ellipse", "relation": "above"}
  ]
}
```

省略宽度时为 1，高度和深度默认等于宽度。默认形状与第一个物体相同，首个物体默认是矩形。
没有写关系的后续物体会紧贴上一个物体右侧。颜色自动分配，也可以用 `color` 指定 `#RRGGBB`。

## 画一个有四条腿的桌子

```json
{
  "composition_id": "cmp_001",
  "view": "left",
  "objects": [
    {"id":"top","shape":"box","width":6,"height":0.4,"depth":3,"color":"#BF8256"},
    {"target":"top","relation":"below","width":0.4,"height":3,"dx":-2.5,"dz":1,"color":"#584338"},
    {"target":"top","relation":"below","width":0.4,"height":3,"dx":2.5,"dz":1,"color":"#584338"},
    {"target":"top","relation":"below","width":0.4,"height":3,"dx":-2.5,"dz":-1,"color":"#584338"},
    {"target":"top","relation":"below","width":0.4,"height":3,"dx":2.5,"dz":-1,"color":"#584338"},
    {"target":"top","relation":"above","width":1,"color":"#328A82"}
  ]
}
```

## 同一个底座上的球、圆柱和圆锥

最短的叠放例子是 `"objects":[{"shape":"cylinder"},{"shape":"sphere","relation":"above"}]`。要把多个物体并排放在同一块底座上，让它们都引用底座的 `id`，用 `dx` 向左或向右挪。

```json
{
  "composition_id": "cmp_001",
  "objects": [
    {"id":"base","shape":"box","width":7,"height":0.35,"depth":2.8,"color":"#45627A"},
    {"target":"base","shape":"sphere","width":1.8,"relation":"above","dx":-2.2,"color":"#DF6847"},
    {"target":"base","shape":"cylinder","width":1.7,"height":2.3,"relation":"above","color":"#30968D"},
    {"target":"base","shape":"cone","width":2,"height":2.8,"relation":"above","dx":2.2,"color":"#E2A334"}
  ]
}
```

球体只填 `width` 就能指定直径。分别填宽、高、深可得到椭球。圆柱和圆锥竖直放置，宽和深是底面的两个直径，高度由 `height` 指定。曲面以多边形近似，明暗是分层填色。球的上下锚点是空间中的两极投影，可能位于可见轮廓以内。

## 位置和检查

- `rect`、`ellipse`、`triangle` 用于二维，按输入顺序覆盖。三维场景可混用 `box`、`sphere`、`cylinder`、`cone`，也可写长方体、球、圆柱、圆锥。可从左上方或右上方透视观察。默认 `view` 为 `right`。两个视角都从前方看。
- 物体尺寸、间隔 `gap`、偏移 `dx/dy/dz` 都用同一套相对单位。先沿指定方向对齐包围盒边缘，其他轴居中，再应用偏移。正方向为右、上、前。间隔默认 0。整组会重新居中，移动唯一物体不会改变画面。
- `center` 让中心重合。三维还支持 `in_front_of` 和 `behind`。碰撞检查使用轴对齐包围盒，曲面本身尚未相交也可能因包围盒重叠而被拒绝。遇到重叠时增大间隔或调整偏移。循环引用、重叠或无法确定遮挡顺序时工具会保留原画面。
- 支持中文别名，形状可写矩形、圆、椭圆、长方体，关系可写上方、下方、左边、右边、居中、前方、后方。若客户端严格校验枚举，请使用英文值。
- 最多 128 个物体。名称只在本次调用内有效，默认依次为 `item1`、`item2` 等。外边距 `padding` 使用像素，默认是画布短边的 8%。
- 在顶层加 `"preview_only": true` 可只算位置。检查后用相同参数去掉这个字段再调用一次即可落笔。返回的 `objects` 按绘制顺序排列，通过 `id` 匹配。坐标从画布左上角起，以像素计，向右和向下为正。`top`、`bottom` 是上、下边或面的中心投影，`center` 是物体中心投影，`bounds` 是遮挡前的 [左, 上, 右, 下]。坐标保留两位小数，可作为后续 `draw` 的参考。
- 用 `get_canvas` 看图。要改刚画的一组，先调用一次 `undo` 再提交整组。工程记录普通绘图命令，重新编辑关系需要保留输入 JSON。
