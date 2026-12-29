# 检查和局部修正画稿

`review_drawing` 可以测量已经画好的笔画，先预演再修改。下面这幅画的太阳是第 1 笔，后面的山挡住了大半个太阳。工具只移动太阳，保留其余 51 笔的坐标、大小和绘制顺序。

| 原图 · 遮挡 82.48% | 自动移位 · 遮挡 0% |
|---|---|
| ![太阳被山挡住](examples/sunset-before.png) | ![太阳移到山上方](examples/sunset-after.png) |

## 让工具找空位

1. 建立 640 × 420 的空白画布，底色用 `#FB9B70`。把[湖景参数](examples/sunset.json)里的 `composition_id` 换成实际 ID，调用一次 [draw_curves](draw-curves.md)。
2. 调用 `review_drawing`，传入下面的参数。只想检查时可以省略 `auto_place`。

```json
{"composition_id":"cmp_001","stroke":1,"auto_place":true}
```

3. 比较 `before` 和 `after`。在湖景中，太阳中心从画布高度的 44.05% 移到 18.57%，前后都覆盖 9,263 个像素。预演时 `applied` 为 `false`，画布不变。
4. 若要采用新位置，重复调用并加上 `apply:true`。示例中的 `revision` 请换成上一步返回的实际值。画布版本号不匹配时，工具会拒绝修改。

```json
{"composition_id":"cmp_001","stroke":1,"auto_place":true,"apply":true,"revision":2}
```

5. 再次检查返回的 `command_range`，或用 `get_canvas` 查看画面。一次 `undo` 可以撤销整次修正。

## 选中需要修改的笔画

`stroke` 指画布命令序号，从 1 开始，省略时选最后一条。设置过图层、画过其他内容时，编号也会往后排。建议直接使用正式绘画结果中的 `command_range`，两端都包含在内。`stroke`、`command_range`、`command_ranges`、`object_id` 四种选法互斥。

- `draw_curves` 返回整组的编号范围，也为 `strokes` 中的每一项返回范围。重复笔画展开后，每个副本都有自己的编号。
- [draw_figure](draw-figure.md) 返回整个人物或动物的编号范围。一起选中可以保持道具、关节和身体之间的相对位置。

### 野花示例

在[野花画稿](examples/meadow.json)中，先按花心坐标找到花头，再按终点找到对应的茎。下表按空白画布从第 1 条命令开始、依次展开重复笔画计算。左列的数组下标从 0 开始，右侧命令号从 1 开始。实际改稿以本次 `draw_curves` 返回的各项 `command_range` 为准。

| 花的位置与花心 | `strokes` 下标（茎 / 花头） | 茎命令号 | 花头命令范围 |
|---|---|---|---|
| 左下 (22, 61) | 4 / 29–33 | 45 | 180–232 |
| 中上 (40, 33) | 2 / 19–23 | 43 | 60–120 |
| 右侧 (72, 53) | 3 / 24–28 | 44 | 121–179 |

只检查左花的花头时，取下标 29 的起始命令到下标 33 的结束命令。不要直接选 45–232，这会选中中间的叶片和另外两朵花的花头。示例已给三朵花的茎和花头分别标记 `flower_left`、`flower_top`、`flower_right`。叶片和草地不分组。

用新版 `draw_curves` 绘制示例后，调用 `review_drawing` 预演移动左花。替换画布 ID 后，以下两种写法任选其一。第二种也适用于编号相同的无标签旧画稿。

```json
{"composition_id":"cmp_001","object_id":"flower_left","center":[34,75]}
```

```json
{"composition_id":"cmp_001","command_ranges":[[45,45],[180,232]],"center":[34,75]}
```

确认预演后带上返回的 `revision` 和 `apply:true` 重调，一次撤销即可还原。多段共用外接框，支持检查、平移、等比缩放和换色。`front` 和 `auto_place` 只支持单个连续区间。区间不可为空或重叠，相邻区间自动合并。返回 `command_ranges`，预演修改时还有 `after_ranges`，仅单段另有旧版单数形式。遮挡按原有笔序计算，不能仅凭遮挡率推断其他笔画未变。这些操作只修改数字画稿。

### 只把大花的橙色花瓣换成蓝色

打开保留了笔画的野花工程。先用下面的参数调用 `review_drawing`，查看中上方这朵花用了哪些颜色。把 `cmp_001` 换成你的画布 ID。

```json
{"composition_id":"cmp_001","object_id":"flower_top"}
```

在 `before.base_colors` 中，橙色 `#E45831` 和浅黄色 `#FFE2AB` 各有 14 笔。前者是花瓣，后者是花瓣上的细线。只选橙色预演换色。

```json
{"composition_id":"cmp_001","object_id":"flower_top","recolor":{"from":"#E45831","to":"#3865D2"}}
```

返回的 `changed_commands` 应为 14，`after.base_colors` 中有 14 笔蓝色，画布仍是原稿。要实际换色，在同一组参数中加上 `"apply":true` 和预演返回的 `revision`。若画布版本已变化，先重新预演。一次 `undo` 可以还原全部花瓣。

没有标签的旧版野花工程也可以改。核对笔画顺序与上表一致后，把两次调用中的 `"object_id":"flower_top"` 换成 `"command_range":[60,73]`。仅有一张 PNG 时无法按笔画换色。

`base_color_count` 统计选区内不同底色的总数，`base_colors` 最多列出使用次数最多的 16 种。已知色值即使没列出也可以替换。匹配使用笔画原始颜色，支持三位或六位十六进制 RGB。渐变终点、透明度和光照设置保持原样，画面上的像素颜色可能与底色不同。选区内没有匹配颜色时会报错，换成原色不会产生撤销记录。

## 指定修改方式

| 参数 | 效果 |
|---|---|
| `"recolor":{"from":"#E45831","to":"#3865D2"}` | 替换选区内所有匹配的笔画底色。与位置、大小和顺序修改分开调用 |
| `"auto_place":true` | 寻找最近的无遮挡矩形，保持大小和绘制顺序。单独使用 |
| `"center":[50,50]` | 将所选笔画的外接框中心移到画布中心 |
| `"target":[10,20,80,90]` | 等比缩放并居中放入指定区域，顺序为左、上、右、下。与 `center` 任选其一 |
| `"front":true` | 把选中的笔画放到当前图层最前方。可以和 `center` 或 `target` 合用 |

位置使用 0 到 100 的画布百分比。修改前默认只预演。没有实际变化时，`applied` 仍为 `false`，不会产生新的撤销记录。置前会改变相关笔画编号，预演中的 `after_range` 表示预计范围，正式修改后用返回的 `command_range`。

## 读懂检查结果

- `bounds`、`center` 使用百分比。`bounds_px` 和 `visible_bounds_px` 是像素外接框，右边界和下边界不包含在内。`aspect_ratio` 是实际像素宽高比。
- `painted_pixels` 统计有颜料的像素，`perimeter_px` 按像素格边缘计算周长，包含孔洞。毛发、水彩和投影也会影响测量。
- `covered_percent` 按颜料的不透明度加权，统计后画的笔画及上方图层遮住了多少。同色也算遮挡。所选图层自身的透明度单独报告为 `layer_opacity`。
- `findings` 中可能出现 `empty`、`hidden`、`partly_covered` 或 `touches_edge`。部分遮挡达到 1% 时才标记。触边只表示碰到了画布边缘，无法据此断定画面被裁坏。

自动移位按外接框搜索，四周预留约画布短边的 2.5%，最少 1 像素。它会避开后续笔画和上方可见图层，可能盖住更早画的内容。找不到足够空间时可指定更小的 `target`。工具不能判断日落时半遮的太阳是否符合创作意图。

从所选范围开始到画稿末尾，当前支持连续的自由笔画和角色笔画。中间有切换图层、擦除、滤镜或其他不支持的命令时会报错。修改会重放画稿，复杂画面耗时更长。几何形状、笔触大小和阴影会受像素取整影响，以预演结果为准。
