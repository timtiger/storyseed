# 给角色摆姿势

在已有画布上调用 `draw_figure`。把示例中的 `cmp_001` 换成 `create_composition` 返回的画布 ID。想画一个挥手的人，只需两项。

```json
{"composition_id":"cmp_001","pose":"wave"}
```

![同一挥手动作的骨架与插画、闭眼的猫和狐狸](examples/figure-lineup.png)

[上图的四次调用](examples/figure-lineup.json)使用 1120 × 280 的画布，底色为 `#FFF1DA`。按顺序将数组中的每个对象分别发给工具，每次调用都能单独撤销。除锦鲤外，其余示例均用这个底色。

## 从姿势开始

| 想画的内容 | 参数 |
|---|---|
| 人物 | 默认 `subject:"person"`，可选 `pose` 为 `stand`、`wave`、`stride`、`jump` |
| 猫或狐狸 | `subject:"cat"` 或 `subject:"fox"`，目前只支持坐姿，省略 `pose` 即可 |
| 表情 | `expression` 选 `smile`、`closed` 或 `surprised` |
| 比例 | 人物的 `head_scale` 取 0.75 到 1.25，默认 1。肩线和四肢长度随头身比例调整 |
| 颜色 | `color` 指定外套或毛色。人物的 `skin` 指定肤色。都用 `#RRGGBB` |
| 镜像 | `mirror:true` 将人物、道具和锚点一起水平翻转 |
| 构图 | `fit:"frame"` 保持固定比例。`fit:"content"` 根据关节、笔宽和道具位置估算范围，等比居中放进 `bounds` |
| 骨架 | `style:"skeleton"` 在画布上绘制关节和连线。省略时画完成的插画 |
| 预演 | `preview_only:true` 只返回坐标和绘制计划，画布保持不变 |

![站立、挥手、迈步、跳跃](examples/figure-poses.png)

[四种姿势的参数](examples/figure-poses.json)使用 1160 × 290 的画布。姿势是二维正面插画。人物服装和发型、动物的坐姿来自内置设计。自定义骨架适合画其他轮廓。

## 让手够到一个位置

画布与角色各有一套坐标，原点均在左上角，向右、向下为正。

1. 用 `bounds:[左,上,右,下]` 指定画布上的百分比矩形，默认占整页。默认模式在矩形内居中放置最大正方形，最小边长 32 像素。宽画布上人物仍保持原有比例。
2. 在正方形内用 0 到 100 指定 `left_hand`、`right_hand`、`left_foot`、`right_foot`。手部目标是手掌中心，脚部目标是脚踝。左右按镜像前画面上的方向命名。
3. 引擎保持两段肢体的长度，计算肘和膝的位置。超出伸展范围、过于靠近关节或手掌太靠上时会调整目标。检查 `adjusted_targets` 和实际落点。求解器没有处理身体碰撞，手可能与脸或身体重叠。

```json
{
  "composition_id":"cmp_001",
  "bounds":[0,0,50,100],
  "right_hand":[80,23],
  "preview_only":true
}
```

返回值中，`frame` 是像素形式的 `[左,上,宽,高]`。`local_anchors` 为镜像前的局部关节位置，`anchors` 为最终像素位置，可直接用于 [draw_curves](draw-curves.md) 的 `units:"px"`。关节名称不会因镜像而互换。预演后去掉 `preview_only` 即可落笔。

## 检查角色的位置

画完以后，将 `command_range` 交给 [`review_drawing`](review-drawing.md) 可检查整个角色被后续笔画遮住的比例。也可以用 `center` 移动整个角色，或用 `target` 等比缩放。角色移位后，原来返回的像素锚点不再对应新位置。

## 拆开角色逐笔修改

同时设置 `"preview_only":true` 和 `"return_strokes":true` 可以只取画稿。返回的 `draw_curves` 对象就是一次完整的工具输入，里面的 `strokes` 已按落笔顺序排列，坐标与笔宽都使用像素。比如，可以改掉外套的颜色或拿掉一笔，再把这个对象交给 `draw_curves`。这样只落笔一次。默认省略画稿，便于小模型只看锚点。

## 把道具画到手里

给 `parts` 中的道具指定 `at`，该关节就成为笔画的原点。偏移量可为负，方向与角色坐标相同。下例把旗杆画在手的后面。改变姿势时，旗杆始终跟着手掌移动。

```json
{
  "composition_id":"cmp_001",
  "pose":"wave",
  "parts":[{
    "at":"right_hand",
    "behind":true,
    "strokes":[
      {"brush":"pen","points":[[0,6],[0,-18]],"width":1,"color":"#674336"},
      {"brush":"fill","points":[[0,-17],[16,-13],[0,-9]],"corners":[1,2,3],"color":"#E84832"}
    ]
  }]
}
```

可用锚点见预演结果。例如人物有 `head`、`neck`、`pelvis` 和左右两侧的肩、肘、手、髋、膝、脚、眼。宠物有 `left_ear`、`nose`、`right_paw`、`tail_tip` 等。默认道具画在前面，`behind:true` 会把整组放到角色后面。骨架模式只画关节和连线。

旗杆高出角色方框时，顶层加 `"fit":"content"`。例如，把上例旗杆起点和终点改为 `[[0,6],[0,-42]]`，旗面三个点改为 `[[0,-41],[20,-36],[0,-31]]`。人物和旗杆会一起缩小，手仍然握在杆上。此时 `frame` 表示变换后的局部坐标系，原点可能落在画布外。实际落点请用 `anchors`。估算会预留约 5% 边距，弧线、柔边与投影可能越过估算范围。动作或道具改变时，缩放比例也会变化。

## 画没有预设的对象

![两种翼角的蜻蜓](examples/dragonfly.png)

[这两只蜻蜓](examples/dragonfly.json)使用 800 × 400 的画布。翅膀、尾巴和头部共用同一套笔画。第二只只改变了翼尖和尾尖的关节位置以及在页面中的摆放位置。

从最简单的一对翅膀开始。先给胸部和翼尖命名，再在胸部与右侧翼尖之间画一笔，复制到左翼。

```json
{
  "composition_id":"cmp_001",
  "subject":"custom",
  "joints":{"body":[50,45],"tail":[50,85],"left":[10,25],"right":[90,25]},
  "bones":[{"path":["body","tail"],"width":4,"color":"#154459"}],
  "parts":[{
    "at":"body","to":"right",
    "copies":[{"at":"body","to":"left","flip":true}],
    "strokes":[{"points":[[0,0],[48,-8],[100,0]],"width":24,"color":"#41979E"}]
  }]
}
```

- `joints` 支持 1 到 64 个命名点。`bones` 把 `path` 中相邻的名字连成线段。骨骼默认宽度为 4，可单独指定颜色和宽度。
- 只给 `at` 时，笔画使用相对该关节的偏移。再给 `to` 时，局部 `[0,0]` 对准起点，`[100,0]` 对准终点。横向顺着骨骼，纵向向其右侧延伸。笔宽也按骨长缩放。
- `copies` 复用整组笔画。`flip:true` 在定位之前把局部纵坐标取反，适合画成对的部件。每个副本独立给出 `at` 和可选的 `to`。
- `parts` 使用 `draw_curves` 的笔刷和曲线。线条请给出 `width`，填色省略宽度。用 `copies` 代替 `repeat`。默认模式要求关键点在角色方框内，粗笔和投影可能越过方框，在画布边缘裁切。
- 单次调用最多展开 128 笔，包含角色本身、骨骼、部件和副本。操作按组撤销。保存后要用支持 `smooth_fill` 的版本打开。

## 用中线控制身体粗细

![同一条锦鲤的两种姿态](examples/koi.png)

给一条骨骼指定 `widths`，按顺序写出各关节的直径，就能沿平滑中线画出由粗到细的身体。下面这段会画出鱼身，加上鱼鳍、花纹和眼睛的[完整参数](examples/koi.json)使用 900 × 450 的画布，底色为 `#0D4453`。

```json
{
  "composition_id":"cmp_001",
  "subject":"custom",
  "joints":{"nose":[20,38],"gill":[35,40],"waist":[48,47],"bend":[60,58],"base":[73,62]},
  "bones":[{
    "path":["nose","gill","waist","bend","base"],
    "widths":[17,27,25,15,7],
    "color":"#FFF0CC"
  }]
}
```

每个直径大于 0 且不超过 100，数量与 `path` 一致。`width` 与 `widths` 任选其一。改变关节时，绑在两点之间的部件会一起旋转和缩放。弯折幅度很大时，花纹仍有可能超出身体轮廓。
