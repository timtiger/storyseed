# 用几个关键点画出自然笔触

新建大画布、查看缩略图和导出原图，见[多分辨率绘制](#多分辨率绘制)。

在已有画布上调用 `draw_curves`。把下面的画布 ID 换成 `create_composition` 返回的值。画一片叶子只需三个点，依次是叶柄、弯曲处和叶尖。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"points":[[25,80],[42,36],[79,16]],"width":13,"color":"#397360"},
    {"points":[[25,80],[42,36],[79,16]],"width":0.6,"color":"#F1DBA3"}
  ]
}
```

默认横纵坐标分别从 0 到 100，左上角为原点，向下是正方向。笔宽按画布短边的百分比计算。顶层设置 `"units":"px"` 后，坐标和笔宽都使用像素，方便直接使用 `draw_scene` 返回的锚点。画布边缘会裁掉超出范围的笔触。

| brush | 适合的画法 |
|---|---|
| `ink` | 默认墨笔，沿路径逐渐加粗再收尖 |
| `pen` | 等宽线，适合叶脉、边线 |
| `pencil` | 有颗粒和轻微抖动的铅笔 |
| `graphite` | [石墨铅笔](#石墨铅笔)，笔尖勾线、笔侧铺灰，支持八档硬度、压力变化与[纸面叠画](#纸面叠画) |
| `stump` | [纸擦笔](#纸擦笔)，沿路径推开同层软铅留下的浮粉 |
| `lift` | [可塑橡皮](#可塑橡皮)，从暗面提取亮部，露出原来的纸色或透明度 |
| `wash` | 柔边半透明色带，可多次叠色。没有模拟水分扩散 |
| `watercolor` | 水彩笔，带不规则湿边、边缘积色和纸纹，可叠色 |
| `fur` | 沿引导线画成束的毛发，`width` 控制毛长 |
| `fill` | 自动闭合并填色，省略笔宽和压力 |

开口曲线至少两个点。闭合轮廓用 `"closed":true`，至少三个点，末尾无需重复起点。每笔最多 256 个点，一次最多 128 笔。

顶层加 `"antialias":true` 可让平涂的弧线和斜边更平滑。旧画稿省略此项时保留原有边缘。带光影的填色和 [`draw_figure` 角色](draw-figure.md) 默认使用平滑边缘。

每条输入笔画可选填 `object_id`，例如 `"flower_left"`。名称区分大小写，不能全为空白，最多 128 个 UTF-8 字节。重复展开的所有副本继承该名称，返回的对应 `strokes` 项也会带上它。同一画布内多次调用的同名笔画属于同组，随工程保存。跨图层等不支持的选择会被拒绝。自由排线可以不填。

每次绘制和每条输入笔画都会返回 `command_range`。把整组或单笔的编号范围交给 [`review_drawing`](review-drawing.md) 可测量遮挡、调整位置或等比缩放。预演返回的编号只有正式绘制后才能用于检查。

想让枝条逐渐变细，可给三个点配上 `"pressure":[1,0.6,0.12]`。每点一个 0 到 1 的数值，覆盖自动收尖。石墨笔压力为零时不落粉，其他线笔仍有最小笔径。需要中间留白时请拆成两笔。`opacity` 控制整笔不透明度。

顶层加 `"preview_only":true` 可检查参数并返回各笔起止像素坐标。正式绘制时按数组顺序叠加，整组可一次撤销。保存含新曲线的工程后，请使用支持 `curve_stroke` 的版本重新打开。

## 石墨铅笔

第一次只需要指定 `"brush":"graphite"` 和路径。默认用 HB 笔尖。下面两笔分别试一下从轻到重再抬笔，以及用 2B 笔侧铺一层灰。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","points":[[12,34],[53,22],[88,34]],"pressure":[0.05,0.95,0]},
    {"brush":"graphite","tip":"side","grade":"2b","points":[[12,66],[53,54],[88,66]]}
  ]
}
```

| 参数 | 怎么用 |
|---|---|
| `grade` | 从浅到深用 `8h`、`4h`、`2h`、`hb`、`2b`、`3b`、`4b`、`6b`，也接受大写。各档是视觉近似 |
| `buildup` | 设为 `true` 让同一笔内的回描逐渐加深。指定 `paper`、选用 `flat` 或开启 `imprint` 时默认开启，其余默认关闭。开启时与 `touch:"classic"` 互斥 |
| `paper` | `medium` 为中纹纸，`smooth` 为光滑纸，`sketch` 为[素描纸](#素描纸)，`textured` 为[粗纹纸](#粗纹纸)，`layered` 用于[叠画与积粉](#叠画与积粉)。省略时扁锋或开启压痕的笔迹默认使用中纹纸，其余沿用旧算法。与 `touch:"classic"` 互斥 |
| `imprint` | 在 8H、4H 或 2H 底稿上设为 `true`，表现[硬笔压痕](#硬笔压痕)。默认关闭 |
| `tip` | 默认 `point` 画线，[`fine`](#细笔尖) 用于容易断续的细节。`side` 铺宽带，`flat` 用[扁锋往返铺灰](#扁锋往返铺灰)。前两种默认宽度为短边的 0.42%，后两种为 3.6%，可用 `width` 覆盖 |
| `pressure` | 每点 0～1，默认 0.62。增加压力会加深、加宽，笔侧的宽度变化小些 |
| `hand` | 0～1，默认 0。让开口石墨线在关键点之间产生弯度和轻重变化。见[手绘变化](#手绘变化) |
| `flow` | 0～1，默认 0。让开口石墨线跨过普通引导点连贯运笔，固定两端与指定的转角。与 `hand` 二选一。见[连贯运笔](#连贯运笔) |
| `touch` | 开口石墨线用 `flick` 在末端提笔，`taper` 让两端对称收尖，[`gesture`](#转弯时加重) 轻起、转弯加重、渐渐提笔。三种自动运笔都要省略 `pressure` |
| `grain` | 0～1，默认 0.75。设为 0 可关掉纸纹和方向纹理 |
| `color`、`opacity` | 默认 `#242426` 和 1。设为 1 时仍由压力和纸纹决定实际落粉量 |

### 多分辨率绘制

先创建项目，再调用 `create_composition`。例如，创建一张横向 8K 白纸可以用下面的参数。

```json
{"name":"兰草","resolution":"8k","background":"#FFFFFF"}
```

| 预设 | 默认宽 × 高 | 宽银幕预设 | 默认宽 × 高 |
|---|---:|---|---:|
| `1080p` | 1920 × 1080 | | |
| `2k` | 2560 × 1440 | `dci2k` | 2048 × 1080 |
| `4k` | 3840 × 2160 | `dci4k` | 4096 × 2160 |
| `8k` | 7680 × 4320 | `dci8k` | 8192 × 4320 |

这里的 `2k` 采用常见显示器的 QHD 尺寸。用 `portrait:true` 交换预设的宽高。方形或自定义画布改用 `width` 和 `height`，单边 1～8192 像素，不能同时给预设。改 `dpi` 不会增加像素数。

**按原生尺寸画。** 把下方 ID 换成新画布返回值，调用 `draw_curves`。同宽高比的不同尺寸可复用这份百分比笔迹。已有像素画稿需同步缩放坐标和笔宽。宽高比变化时建议等比缩放后居中，避免拉伸。

```json
{"composition_id":"cmp_001","strokes":[{"brush":"graphite","paper":"sketch","tip":"fine","grade":"4b","touch":"gesture","width":2,"points":[[20,82],[41,36],[78,24]]}]}
```

**检查构图。** 调用 `get_canvas` 时加上 `max_edge`，范围 1～8192。8K 横图的这次预览为 960 × 540。返回的 `width`、`height` 仍指原画布，`preview_width`、`preview_height` 才是预览尺寸。省略该参数可取原图。预览不会放大或修改画稿。

```json
{"composition_id":"cmp_001","max_edge":960}
```

**导出原图。** 调用 `export` 并明确写出 `supersampling:1`，按原始尺寸返回 PNG。大图可能超过部分 MCP 客户端的消息限制。两个版本都可以用 `export_composition` 将单张图片直接写到工程的 `exports/` 目录。

```json
{"composition_id":"cmp_001","format":"png","supersampling":1}
```

PNG、JPEG 和 WebP 默认 1 倍，可选 2 倍或 4 倍。两个导出工具遵循同一规则。超采样会先重画，再缩回原稿尺寸。2 倍和 4 倍分别需要 4 倍和 16 倍的临时像素。单个临时图层上限为 268435456 像素，8K 可用到 2 倍，4K 可用到 4 倍。多图层还需额外内存。

### 素描纸

画宽叶、长弧线时，如果灰面里出现成排的深浅斑点，可以只把石墨笔的 `paper` 换成 `"sketch"`。四种笔尖都能用。素描纸沿用中纹纸的叠画和压实规则，纸纹更细，反复经过同一处时纹理位置保持固定。建议同一组叠画用相同的纸。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "grade": "6b", "tip": "fine",
    "paper": "sketch", "grain": 0.46, "width": 7,
    "points": [[10,60],[44,30],[88,55]],
    "pressure": [0.35,0.76,0.4]
  }]
}
```

![左列中纹纸，右列素描纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-sketch-sheet.png)

从上到下为 `fine`、`point`、`side`、`flat`。请按最终显示尺寸看图。素描纸缩小后容易丢失粗纹，放大时把 `grain` 拉满又容易显出砂粒感。需要保留大颗粒反差时优先试 `medium`。

[试笔参数](examples/graphite-sketch-sheet.json) · [兰草中纹纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-orchid.png) · [兰草素描纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-orchid-sketch.png) · [实验记录](graphite-plan.md#第十二轮粗笔迹的纸纹)

### 粗纹纸

画岩面、树皮或宽阔的灰面，希望缩小后依然有纸纹，可以用 `paper:"textured"`。先把 `grain` 设在 0.2～0.35，看纸上的灰色是否连贯。换成 `sketch` 可获得更均匀的灰面。两种纸的压痕和叠画规则相同。

![左列素描纸，右列粗纹纸。依次使用细笔尖、普通笔尖、侧锋和扁锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-texture-sheet.png)

下面这笔适合在白纸上试画。用 `get_canvas` 把长边设为 `max_edge:640`，再和原尺寸对照。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "paper": "textured", "tip": "side",
    "grade": "4b", "width": 8, "grain": 0.3,
    "points": [[12,65],[42,34],[72,48],[88,28]],
    "pressure": [0.1,0.68,0.44,0]
  }]
}
```

粗纹只随笔宽逐步增强。笔宽不超过画布短边的约 0.47% 时，纸纹与 `sketch` 一致。沿用旧画稿时无需更换纸张。含新纹理字段的工程请用支持该字段的版本打开。

[四种笔尖试画参数](examples/graphite-texture-sheet.json) · [雪岭完整笔迹](examples/graphite-ridge.json) · [实物对照](graphite-plan.md#第十五轮缩图后的石墨颗粒)

### 叠画与积粉

想让浅灰露出纸纹、深色逐渐连成一片，可以用 `"paper":"layered"`。在同一图层上先用 4B 轻铺，再压实中段。下面两笔在左边共用起点，第二笔提前收住，方便比较两端的纸纹。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","paper":"layered","tip":"flat","grade":"4b",
     "width":10,"grain":0.62,"points":[[12,50],[88,50]],"pressure":[0.12,0.12]},
    {"brush":"graphite","paper":"layered","tip":"flat","grade":"4b",
     "width":10,"grain":0.62,"points":[[12,50],[45,50],[68,50]],"pressure":[0.12,0.92,0.65]}
  ]
}
```

| 抬笔后沿原路叠画 · 粗纹纸 | 同样的笔迹 · 开启积粉 |
|---|---|
| ![粗纹纸试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-textured-coats-4b.png) | ![积粉试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layered-coats-4b.png) |

从左到右分别经过 1、2、4、8 遍，从上到下压力为 0.12、0.36、0.65、0.92。先看最上排，再比较右下角。软铅宽笔重压时差异最大。若希望暗部保留斑驳的岩石质感，继续用 `textured`。极细线和硬铅沿用原粗纹效果。

一笔内往返会按接触次数估算积粉，抬笔再画还能利用前一笔留下的石墨量。即使经过次数相同，两种画法也会有差异。`buildup:false` 只关闭单笔内的重复堆积。旧画稿默认行为不变，带有 `layered` 的画稿请用支持该选项的版本打开。

[单笔往返试色](examples/graphite-layered-returns-4b.json) · [渡鸦笔迹](examples/graphite-layered-raven.json) · [压力实验](graphite-plan.md#第十六轮压力与石墨沉积)

### 纸擦笔

用 `draw_curves` 在白纸上先画一条 6B 竖线，再横向擦过中间。把第二笔的点序反过来，拖出的灰尾就会换到左侧。需要清晰的轮廓和亮丝时，最后再补。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","paper":"layered","grade":"6b","width":6,
     "points":[[50,25],[50,75]],"pressure":[0.8,0.8]},
    {"brush":"stump","width":28,"opacity":1,
     "points":[[27,50],[74,50]],"pressure":[0.85,0.85]}
  ]
}
```

![纸擦笔方向和压力](examples/graphite-stump-sheet-960.png)

三列依次为向右擦一次、向左擦一次、向右擦三次。第一行保留原笔迹，下面三行压力依次为 0.35、0.7、1。每格都有各自的纸纹。

- 擦笔默认宽度为短边的 6%，默认压力 0.62，默认强度 `opacity` 为 0.8。擦笔本身不用 `grade`、`color` 或 `paper`。
- 在同一图层连续使用指定了 `paper` 的石墨笔和擦笔。空白处、只有硬铅的底稿没有可移动的浮粉。中间改用其他画种或不记录沉积的旧笔触会中断该层的浮粉记录。
- 擦笔会混合接触处的图层像素。建议把石墨画放在独立图层，避免带动同层已有的颜色。大面积全黑且没有浓度差时，先减少铺灰或留出亮带。
- 整组支持撤销、重做和工程重开。擦拭依赖底稿，`review_drawing` 暂时只能测量最后一次擦拭之后的笔迹。需要检查原始轮廓时请在擦拭前检查。旧版引擎无法打开含 `graphite_smudge` 指令的新画稿。

[方向试色参数](examples/graphite-stump-sheet-960.json) · [渡鸦底稿](examples/graphite-stump-control.json) · [渡鸦擦拭版](examples/graphite-stump-raven.json)

### 石墨柔边

画远山时希望山脊慢慢融进雾里，画船身时又希望轮廓清楚，可以给每笔 `graphite` 分别设置 `feather`。值为 0 到 1，表示从笔迹外缘向内渐淡的半径占比。省略或填 0 保留原笔尖，0.5 柔化外半圈，1 从中心向外渐淡。

![三档边缘与局部高光](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feather-control.png)

试色从上到下分别为 0、0.5、1。最下方另用一笔橡皮提亮。可将[完整四笔参数](examples/graphite-feather-control.json)的 `composition_id` 换成当前画布 ID，调用 `draw_curves`。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","grade":"6b","paper":"layered","grain":0.12,
     "width":14,"feather":0.5,"points":[[15,50],[85,50]]}
  ]
}
```

画远景可先试 0.8，近景轮廓可先试 0.15。柔边会减少外圈积粉，视觉上笔迹可能变窄。想保持覆盖范围，可适当增大笔宽。需要整笔变浅时调低 `opacity`。实际接触半径小于等于 1 像素时保留原覆盖，1 到 2 像素间逐渐启用柔边，细线请在最终尺寸检查。

[雾湖独钓笔迹](examples/graphite-feather-lake.json) · [同路径原笔尖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lake-hard.png) · [实验记录](graphite-plan.md#第二十轮石墨柔边与免费模型测试)

### 单侧柔边

画沙丘时，沿着沙脊从左往右走笔。让上沿清晰、下沿渐淡，可设 `feather: [0.12, 1]`。两个数分别控制**沿运笔方向的左侧和右侧**，各取 0 到 1。往右画时左侧在上方，往下画时左侧在画布右方。曲线两侧跟着笔势转动。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","grade":"6b","paper":"layered","width":16,
     "feather":[0.12,1],"points":[[12,62],[42,38],[66,47],[88,42]],
     "pressure":[0,0.86,0.73,0]}
  ]
}
```

![四笔对照](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-edges-960.png)

从上到下，前三笔向右画，依次用 `0`、`[0,1]`、`[1,0]`。第四笔向左画，用 `[1,0]`，渐淡方向和第二笔相同。反向重画时记得交换两个数，并反转逐点压力。纸纹、侧锋纹路和自动运笔仍可能影响成图。练习时建议先用较宽的普通笔尖，两侧同样柔和时直接填单个数。

[四笔参数](examples/graphite-edges-960.json) · [风过沙脊笔迹](examples/graphite-edges-dunes.json) · [实验记录](graphite-plan.md#第二十一轮单侧柔边)

### 可塑橡皮

先用软铅压出灰面，沿亮部走向轻擦。下面这组 `draw_curves` 指令先铺一笔 6B，再用橡皮轻起、按实、提起，擦出一条中段较亮的弧线。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","paper":"layered","tip":"flat","grade":"6b","width":32,
     "points":[[12,50],[88,50]],"pressure":[0.9,0.9]},
    {"brush":"lift","width":5,"opacity":0.85,
     "points":[[22,54],[49,47],[78,52]],"pressure":[0.12,0.92,0]}
  ]
}
```

![四档力度与三档遍数](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-sheet.png)

每格上方是宽擦痕，下方是细线。从左到右擦 1、2、4 遍，从上到下压力为 0.18、0.42、0.70、1。需要灰亮的反光时先轻擦一遍。眼部亮点可以另起一笔加强。需要保留纸纹时，避免连续重擦。

细羽丝建议先擦一遍，在目标分辨率检查后再决定是否加重。分成四笔重擦同一条细线时，试色中 960 像素宽画布的累计提亮量比 8K 高约 16%。完全沿原路重擦时，建议使用下面的 `passes`。

- 默认宽度为短边的 3%，压力 0.62，强度 `opacity` 为 1。橡皮不指定 `color`、`grade`、`paper` 或 `tip`。同一遍中取最强接触。
- 在同一图层连续使用带 `paper` 的软铅、纸擦笔和橡皮。中间换用其他画种会中断这层的浮粉记录。空白处和只有硬铅的压痕不会被提亮。
- 橡皮按浮粉量和压实程度向本轮石墨绘制前的底色恢复。若同层叠画多种铅笔，无法单独取出某一笔。想保留特定底稿时，建议分层绘制。
- 支持撤销、重做、保存和重新打开。旧引擎无法识别 `graphite_lift`。和纸擦笔一样，`review_drawing` 的遮挡分析不能跨过提亮操作。

[白羽笔迹](examples/graphite-lift-plume.json) · [渡鸦提亮笔迹](examples/graphite-lift-raven.json) · [试色参数](examples/graphite-lift-sheet.json) · [实验记录](graphite-plan.md#第十八轮橡皮提亮)

### 沿原路反复提亮

下例在灰面上擦出一道水面反光。用 `passes` 指定相同力度沿原路擦几遍，取 1 到 8 的整数，默认 1。只适用于 `lift`。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","grade":"6b","tip":"side","paper":"layered","width":18,
     "points":[[15,50],[85,50]],"pressure":[0.92,0.92]},
    {"brush":"lift","width":0.4,"passes":4,
     "points":[[28,50],[49,49.7],[72,50]],"pressure":[0.05,0.93,0.05]}
  ]
}
```

一条路径只记一笔。配合 `repeat` 时，每条复制出的路径都按指定遍数擦拭。要逐遍改变力度、偏移路径或单独编辑，请分笔绘制。

![月下芦苇](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-moon.png)

[月下芦苇笔迹](examples/graphite-lift-moon.json) · [反复提亮试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-passes.png) · [跨分辨率实验](graphite-plan.md#第十九轮反复提亮与宽笔铺灰)

### 连贯运笔

画兰叶、发丝或长弧线时，想让笔势连贯地经过多个引导点，可以在开口石墨线上加 `"flow":0.55`。起点、终点和 `corners` 指定的转角保持原位。其他引导点可能偏离原坐标，幅度由 `flow` 控制，取值 0～1。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "tip": "fine", "grade": "4b",
    "touch": "gesture", "flow": 0.55, "seed": 17,
    "width": 1.4, "curve": "natural",
    "points": [[12,84],[26,51],[44,32],[65,24],[88,29]]
  }]
}
```

| 画法 | 选项 | 保持原位的点 |
|---|---|---|
| 花茎上要精确连接分枝 | `hand` | 所有关键点 |
| 兰叶随风弯曲 | `flow` | 两端和标出的转角 |
| 需要精确沿线描摹 | 两项都省略 | 原始曲线上的所有采样点 |

![每行从左至右对照两种运笔，逐行增加关键点](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-flow-sheet.png)

[试笔纸](examples/graphite-flow-sheet.json)左列用 `hand`，右列用 `flow`，从上到下用 5、9、17、33、65 个引导点。两列都用同一个种子。对照[兰草习作](examples/graphite-orchid.json)，主茎用 `hand` 保住分枝的位置，长叶用 `flow`。

- `flow` 和 `hand` 二选一。两者都不能用于闭合笔迹或 `touch:"classic"`。如果只是想固定平滑曲线的连接点，选 `hand`。标记 `corners` 会同时改变曲线的转折形状。
- 使用 `flow` 时，显式 `pressure` 保留原本的压力插值。省略压力时，沿整段调整轻重。原本为零的提笔处仍为零。
- `seed` 是笔画级的非负整数。省略时 `flow` 用起终点确定变化，同端点的线可分别指定不同的种子。每个重复副本单独变化。需要复现时保留所有参数，包括画幅。

### 手绘变化

同一笔需要画好几次时，可以先试 `"hand":0.55`。下面这一条指令画出六条线，每条线的起止点仍然对齐。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "tip": "fine", "grade": "4b",
    "touch": "gesture", "hand": 0.55, "seed": 17,
    "points": [[12,20],[88,20]], "width": 1.2,
    "repeat": {"count": 6, "step": [0,12]}
  }]
}
```

![试笔纸左侧关闭变化，右侧使用较强的手绘变化](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-hand-sheet.png)

[试笔纸参数](examples/graphite-hand-sheet.json)使用 970 × 414 白纸。左边 `hand:0`，右边 `hand:0.9`。两列落在纸面不同位置，纸纹也会有差异。

- 想固定叶脉交点、发梢或折角，就把这些位置写进 `points`。若给了 `pressure`，关键点上的压力也固定，两个零压力点之间保持空白。两点之间的线可能偏离原轨迹，精确制图时省略 `hand`。
- `hand` 可搭配自动运笔、手写压力或默认压力。仅用于开口石墨线，不能与 `classic` 同用。设置了 `hand` 后可以加笔画级 `seed`，范围为 0～4294967295。省略时由输入路径决定。相同路径叠画想换一种变化时，换一个 `seed`。
- `repeat.variation` 控制整体大小和角度，`repeat.seed` 控制这组变化。`hand` 在各副本定位后调整内部笔迹。想让一排线的端点对齐，就省略 `repeat.variation`。

### 细笔尖

画绒毛、细枝或胡须时，如果线条中段被纸纹打断，先试 `"tip":"fine"`。它沿用普通笔尖的路径、笔宽和压力，减弱大块纸纹造成的明暗起伏。想让线本身更细，调小 `width`。

```json
{
  "composition_id":"cmp_001",
  "strokes":[
    {"brush":"graphite","tip":"fine","grade":"2b","paper":"medium",
     "width":0.25,"pressure":[0.34,0.21,0],"points":[[16,72],[45,36],[84,25]]}
  ]
}
```

也可以用 `touch:"gesture"` 代替压力数组。保留颗粒时推荐先用默认 `grain`。设成 0 后，两种笔尖画出的路径相同。压力为 0 的线段仍然留白。新笔尖不能与旧版 `touch:"classic"` 混用。

| 普通笔尖 | 细笔尖 |
|---|---|
| ![普通笔尖蒲公英](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion-point.png) | ![细笔尖蒲公英](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion.png) |

放大看右边几粒种子的细柄和伞状绒毛。两份参数只改变了 `tip`。可以直接在 1100 × 900 画布上试用[普通笔尖版](examples/graphite-dandelion-point.json)或[细笔尖版](examples/graphite-dandelion.json)，换成实际画布 ID。想保留干涩、斑驳的笔痕时仍可选 `point`。

### 自动收笔

试着用两笔练习。第一笔从根部落笔，顺着弧线甩出尖端。第二笔轻起、按下、提起。引擎按实际走过的距离分配压力，把各点的压力保存在工程里。中途增加几个点仍能保持收笔的位置。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","touch":"flick","grade":"2b","width":1.2,"points":[[35,82],[49,46],[72,20]]},
    {"brush":"graphite","touch":"taper","grade":"6b","width":3,"points":[[36,82],[57,54],[85,49]]}
  ]
}
```

下面的[草穗习作](examples/graphite-reeds.json)在 900 × 610 白纸上用 49 条输入画出 247 笔。草叶两端收尖，穗芒只在末端提笔。沿引导线重复时，笔迹和压力曲线会一起复制。

![石墨草穗](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-reeds.png)

### 转弯时加重

试着用同一条弧线分别从根部和尖端开始画。用 `gesture` 时沿路径约 38% 处按实，后面逐渐提笔。转弯明显时会在附近多压一点。交换起终点后，笔迹最重的位置也会改变。需要两头均匀收尖时用 `taper`。

```json
{
  "composition_id":"cmp_001",
  "strokes":[
    {"brush":"graphite","touch":"gesture","curve":"natural","grade":"6b",
     "paper":"medium","grain":0.3,"width":4,"points":[[23,76],[46,36],[81,26]]}
  ]
}
```

下面的[试笔纸](examples/graphite-gesture-sheet.json)上半用 `taper`，下半用 `gesture`。每组依次为直线、宽弧线、细弧线。上下两组的路径形状一致，纸面位置不同，所以局部颗粒也有差异。

![两组石墨运笔](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-gesture-sheet.png)

这种运笔只改压力，原有的控制点、笔宽、硬度和纸纹参数保留。若要指定某个位置的确切轻重，去掉 `touch`，改用与点数相同的 `pressure` 数组。[竹子习作](examples/graphite-bamboo.json)里，叶片主要用 `gesture`，细枝用 `flick`，竹竿的宽带直接给定压力。

### 试笔对照

在 900 × 430 白底画布上分别运行[原铅笔参数](examples/graphite-legacy.json)和[石墨笔参数](examples/graphite.json)。两组使用相同的路径、压力、宽度和颜色。新笔左列是笔尖，右列是笔侧，自上而下依次为 2H、HB、2B、6B。底排由左到右用 2B 在原位置画一至四遍。

| 原铅笔 | 石墨笔 |
|---|---|
| ![原铅笔](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-legacy.png) | ![石墨笔](examples/graphite.png) |

默认在单笔内取接触最重处，另起一笔可以叠画。纸纹固定在画布上，移动笔画会接触另一块纸纹。旧画稿仍可用 `pencil`，含 `graphite` 的工程需要支持对应命令的版本。

在 900 × 496 白底画布上运行[转折练习](examples/graphite-turns.json)。第一排右侧看急转的外缘，第二排左侧看压力降到零时的收尾。下半张依次检查重复叠画与短笔。

| 初版石墨笔 | 当前石墨笔 |
|---|---|
| ![初版急转与收尾](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-turns-v1.png) | ![新版急转与收尾](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-turns.png) |

已保存的旧版工程按原效果回放。重新提交旧的 `draw_curves` 参数会使用新版渲染。若要重现初版效果，给每条石墨笔迹加上 `"touch":"classic"`，保留原有的 `pressure`。不影响旧的 `pencil`。

### 往返涂画

想一笔来回铺灰时，打开 `buildup`。下面用一条连续路径经过中部四次，整笔可以一起移动和撤销。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "tip": "side", "grade": "2b", "buildup": true,
    "width": 10, "points": [[15,50],[85,50],[15,50],[85,50],[15,50]],
    "pressure": [0.23,0.23,0.23,0.23,0.23]
  }]
}
```

![横向往返测试](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-passes.png)

使用 900 × 338 白纸和[同一组参数](examples/graphite-passes.json)。上排关闭、下排开启，从左到右各经过中心 1、2、4、8 次。每格只用一笔。纸纹随位置不同，有轻微差异。

引擎根据沿路径走过的距离判断是否再次经过纸面同一点。相邻接触之间的行程在一个笔宽以内时合并，超过一个半笔宽时按完整的一遍处理，中间平滑过渡。因此极短的回擦可能没有明显变化。单笔 `opacity` 限制整笔最终的浓度。旧工程省略 `buildup` 时保留原效果。保存含新参数的工程请用新版打开。

### 纸面叠画

想让两种硬度的铅笔相互影响，给同一图层上连续的石墨笔迹加上相同的 `paper`。先用软笔留下一层石墨，再用硬笔压过，交叠处会加深。反过来，硬笔先压过的纸面较难挂住软笔铅粉。试试交换下面两笔的顺序。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","paper":"medium","grade":"4b","tip":"side","width":18,"points":[[34,12],[65,88]]},
    {"brush":"graphite","paper":"medium","grade":"4h","tip":"side","width":16,"points":[[12,62],[88,38]]}
  ]
}
```

两笔可以分两次调用。切换到其他图层再回来会保留原图层的铅粉。清空、变换、在同一图层上使用其他画笔或使用未启用纸面的石墨笔会结束这一组叠画，即使新笔画在远处。建议在独立图层完成一组。设 `buildup:false` 只关闭单笔内的回描加深，跨笔作用仍然保留。

下图使用更宽的连续往返路径，画布为 723 × 741 白底。题图、测量位置和限制见[第四轮实验](graphite-plan.md#第四轮纸面叠画)。

| [4B 先画](examples/graphite-medium.json) | [4H 先画](examples/graphite-reverse.json) |
|---|---|
| ![软笔打底](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-medium.png) | ![硬笔打底](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-reverse.png) |

### 扁锋往返铺灰

侧锋在窄幅折返处留下浅带时，可以试试 `"tip":"flat"`。扁锋沿运笔方向接触纸面的长度较短，掉头后较快恢复落粉。下面用一条连续路径画三趟。`corners` 指定中间的四个转角，序号从 1 开始。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush": "graphite", "grade": "3b", "tip": "flat", "paper": "smooth",
    "points": [[16,42],[84,42],[84,50],[16,50],[16,58],[84,58]],
    "corners": [2,3,4,5], "width": 16,
    "pressure": [0.28,0.28,0.28,0.28,0.28,0.28]
  }]
}
```

扁锋自动开启纸面叠画，不能配合 `touch:"classic"`。需要沿用原先侧锋的笔迹时，继续使用 `side`。并排试画用同一套路径和压力，只换笔型。

| [侧锋](examples/graphite-smooth-return.json) | [扁锋](examples/graphite-smooth-return-flat.json) |
|---|---|
| ![光滑纸侧锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return.png) | ![光滑纸扁锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return-flat.png) |

### 硬笔压痕

想在软笔铺灰后保留底稿的纹理，给第一笔硬铅加上 `"imprint":true`，后面的软铅沿用同一种纸。开启后，硬笔的颜色和压痕都会变化。软铅单独经过的区域保持原样。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"graphite","grade":"8h","tip":"flat","paper":"smooth","imprint":true,"width":16,"points":[[50,15],[50,85]],"pressure":[0.28,0.28]},
    {"brush":"graphite","grade":"3b","tip":"flat","paper":"smooth","width":16,"points":[[15,50],[85,50],[15,50]],"pressure":[0.28,0.28,0.28],"corners":[2]}
  ]
}
```

| [底稿默认效果](examples/graphite-smooth-return-flat.json) | [开启压痕](examples/graphite-smooth-imprint.json) |
|---|---|
| ![原叠画](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return-flat.png) | ![压痕叠画](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-imprint.png) |

上图使用多次折返的试笔条。示例代码使用更简单的[十字练习](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-cross-imprint.png)，方便检查单层和交叠区域的区别。压痕根据固定的纸面纹理估算，不能据此推算真实握笔力度。

### 落笔前检查间距和方向

要画一组分得开的石墨线，可以先在 `draw_curves` 顶层加上 `preview_only` 和 `check`。下面两笔从同一个点向右上方走，第二笔中段太贴近第一笔。

```json
{
  "composition_id":"cmp_001",
  "preview_only":true,
  "check":{"count":2,"shared_start":true,"direction":"up_right","separate":true},
  "strokes":[
    {"brush":"graphite","width":1,"touch":"taper","points":[[40,80],[45,55],[54,30]]},
    {"brush":"graphite","width":1,"touch":"taper","points":[[40,80],[46,55],[55,30]]}
  ]
}
```

返回的 `check.issues` 中，`crowded` 的 `pairs:[[1,2]]` 指出第 1、2 笔挤在一起。试把第二笔改为 `[[40,80],[56,55],[78,36]]` 再预演。看到 `check.ok:true` 后，去掉 `preview_only` 落笔。**只有预演保证不画。** 正式绘制时即使有间距或方向提醒，画笔仍会执行。

| 检查项 | 含义 |
|---|---|
| `count` | 本批展开重复后的期望笔数，1 到 256 |
| `shared_start` | 与本批第一笔共用起点 |
| `direction` | 笔尖相对自身起点的位置。可选 `up`、`down`、`left`、`right` 和 `up_left`、`up_right`、`down_left`、`down_right`。斜向须同时满足两个方向 |
| `separate` | 检查中段持续贴近的笔迹。返回总对数 `pair_count`，最多列出前 12 对 |
| `suggest` | 配合 `separate:true` 试算替换点。最多 16 笔，每笔最多 32 个点，不使用 `repeat` |

需要具体改法时，把示例里的 `check` 换成下面这组参数。

```json
{"count":2,"shared_start":true,"direction":"up_right","separate":true,"suggest":true}
```

当唯一问题是笔迹拥挤，引擎会尝试绕各自起点转动笔迹。如果返回 `check.suggestion.replace_points`，按每项的 `stroke` 找到对应笔，把整串 `points` 换成建议值，坐标单位沿用输入。全部替换后再预演一次。没有建议时，可以拉开中间点或调整笔宽。引擎不会自行把建议画到画布上。

按意图选一项或多项。笔序从本批的 1 开始，包含重复产生的每一笔。只检查本批首尾分开的石墨线。排查间距时采用标称笔宽和弧线中段，忽略压力、纸纹和已有图层。刻意叠画时省略 `separate`，看成图时仍要检查实际深浅和交叉。

一般情况下建议最多把一笔绕起点试转 36 度。同时指定 `shared_start:true` 和 `direction` 时，为了让较宽的笔迹展开，最大试转角可达 72 度，仍要满足原来的方向限制。接受建议前请确认展开幅度符合构图。

### 同一支笔画羽毛

在 920 × 574 白底画布上运行[羽毛的 128 笔](examples/graphite-feather.json)。放大看羽轴旁边留白的窄线、羽片上的宽笔和根部轻细的绒毛。想试试材质变化，可以只把 `6b` 改为 `hb` 再比较。

![石墨羽毛](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feather.png)

查看[课题计划与试色记录](graphite-plan.md)。

## 二维光影

把 `"light":"top_left"` 和 `strokes` 写在同一层，这次调用中的所有 `fill` 就会一起从左上方受光。模型只需画出轮廓，StorySeed 会沿轮廓生成明暗、高光和柔边投影。试着在正方形画布上用四个点画一颗红果。

```json
{
  "composition_id": "cmp_001",
  "light": "top_left",
  "strokes": [
    {"brush":"fill","curve":"natural","points":[[50,20],[80,50],[50,80],[20,50]],"color":"#DF3A28"}
  ]
}
```

下面两幅画共用[同一组 8 笔](examples/still.json)。新建 680 × 540、底色为 `#FFF3DA` 的画布，替换示例里的 `composition_id` 后即可绘制左图。撤销一次，把顶层 `light` 改成 `top_right` 再画，就得到右图。观察苹果的高光和梨子下的投影，它们会朝相反方向移动。

| 左上来光 | 右上来光 |
|---|---|
| ![左上来光的梨和苹果](examples/still-top_left.png) | ![右上来光的梨和苹果](examples/still-top_right.png) |

- `light` 指光源所在方向，可选 `top_left`、`top`、`top_right`、`left`、`right`、`bottom_left`、`bottom`、`bottom_right`。默认 `none`，保留平涂。单个 `fill` 可以覆盖方向，背景可单独设 `"light":"none"`。旋转重复的色块仍按画布方向受光。
- 有光照的 `fill` 默认带投影。画面部色块或贴在衣服上的花纹时，可在该笔设 `"shadow":false`，避免投影压住下面的颜色。投影可能越过轮廓，到画布边缘会被裁切。
- 在有光照的 `fill` 上用 `gloss` 控制高光，范围 0 到 1，默认为 0.45。示例中梨子用 0.32，苹果用 0.65。设为 0 会去掉镜面高光，保留漫反射明暗。

每个填色轮廓独立估算圆润的表面，按落笔顺序叠加。引擎不会推断物体之间的真实距离或遮光关系。墨笔、毛发、水彩等笔触保留原色。保存后的工程需要支持 `lit_fill` 的版本才能重新打开。

## 自然轮廓与毛发

先画身体的色块，再在边缘内侧画一束毛。下图用了 [10 条输入](examples/hedgehog.json)，其中两条毛发引导线生成了 170 根刺。示例画布为 500 × 390，底色为 `#FFF1D9`。

![刺猬](examples/hedgehog.png)

### 用三个点画一束毛

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"fur","points":[[20,60],[50,40],[80,60]],"width":8,"color":"#663639"}
  ]
}
```

引导线只决定毛根位置，画布上只出现毛发。沿着点的顺序往前走，毛发向前倾斜，默认长在左手边。水平从左往右画时，默认朝上，加 `"side":"right"` 就朝下。反转点的顺序也会改变倾斜方向。顺时针绕身体画一圈时，左侧朝外。

- `width` 指参考毛长，默认是画布短边的 3%。`units:"px"` 下显式传入的长度按像素计算。
- `strands` 指根数，范围 1 到 512。省略时根据引导线长度和毛长估算。开口毛束的两端会自动变短，可以用 `pressure` 逐点指定长度比例来代替这种变化。
- `seed` 默认为 0。换一个非负整数可改变单根毛的长度、弯曲和方向。它与 `repeat.seed` 分别控制毛束内部和整束之间的变化。
- 返回的 `stroke_count` 把每束毛记作一笔，`strand_count` 统计全部毛束的根数。起止点表示引导线两端。预演时看不到毛尖是否被画布边缘裁切，请留出至少一笔毛长的空白。

### 在圆润轮廓上保留尖角

给任何笔刷加 `"curve":"natural"`，曲线会沿着前后几个关键点的方向转弯。它穿过关键点，弧线可能超出相邻两点的包围框。需要严格限制在相邻点之间时用 `"curve":"bounded"`。已有笔刷保留原来的默认算法，毛发默认使用自然曲线。

画耳朵时，可以把耳尖放在第三个点，加 `"corners":[3]`。编号从 1 开始，多个尖角写成 `[3,6]`。设置尖角会自动启用自然曲线，不能与 `bounded` 同时使用。闭合轮廓的末尾不必重复起点。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"brush":"fill","points":[[20,75],[34,45],[68,12],[73,58],[61,79]],"corners":[3],"color":"#C54825"}
  ]
}
```

下图使用 [狐狸完整参数](examples/fox.json)，画布为 780 × 780，底色为 `#FFF1D9`。先后绘制夜空、身体、脸颊和尾巴，毛发分布在各自的色块上。保存含毛发的工程后，需要使用支持 `fur` 的版本重新打开。

![蜷睡的狐狸](examples/fox.png)

## 水彩笔

给一笔设置 `"brush":"watercolor"` 就可以使用默认水量和纸纹。下面用三点画出一片花瓣，再绕起点转六次，得到七片花瓣。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {
      "brush": "watercolor",
      "points": [[50,50],[52,33],[55,25]],
      "width": 23,
      "pressure": [0.15,1,0.6],
      "color": "#CF4228",
      "repeat": {"count":7,"variation":0.45,"seed":71}
    }
  ]
}
```

| 想要的效果 | 调整方法 |
|---|---|
| 边缘更清晰、颜色更实 | 把 `water` 从默认 0.65 降到 0.2 |
| 边缘晕开、内部更淡 | 把 `water` 提高到 0.9，给轮廓多留一点空白 |
| 纸纹更明显 | 把 `grain` 从默认 0.55 提高到 0.9 |
| 保留底下的线稿 | 把 `opacity` 从默认 0.78 降到 0.4，或最后勾线 |

三个参数的范围都是 0 到 1，只有水彩笔接受 `water` 和 `grain`。同一笔的落点先合并，再沿外缘积色。分成多笔叠画会加深交叠区域。每笔独立生成湿边，已画好的颜料不会随下一笔流动。纸纹只在涂色区域出现。保存含水彩笔的工程后，请使用支持 `watercolor` 命令的版本打开。

### 花卉对照

在 660 × 760 画布上使用 `#FFF9EE` 底色，调用[花卉示例参数](examples/poppies.json)。两张图使用相同的路径、笔宽、压力和透明度。对照图将水彩笔换成 `wash`，去掉 `water` 和 `grain`，并把原本省略的水彩透明度显式设为 0.78。

| 柔边淡彩 | 水彩 |
|---|---|
| ![淡彩花卉](examples/poppies-wash.png) | ![水彩花卉](examples/poppies-watercolor.png) |

## 一笔画出多片花瓣

给一笔加上 `repeat`，`count` 就是包含第一笔在内的总数。下面只写一片花瓣，让引擎绕第一个点旋转，画出整朵花。

```json
{
  "composition_id": "cmp_001",
  "strokes": [
    {"points":[[50,50],[53,34],[50,20]],"width":10,"color":"#E45831","repeat":{"count":12,"variation":0.35}}
  ]
}
```

| 想画什么 | 每笔的 `repeat` 参数 | 排列方式 |
|---|---|---|
| 花瓣 | `{"count":12}` | 绕第一点顺时针均分一圈 |
| 一圈花蕊 | `{"count":10,"center":[50,50]}` | 绕指定中心旋转，第一笔可从圆周开始 |
| 五条平行线 | `{"count":5,"step":[4,0]}` | 每笔向右平移 4 个单位 |
| 起伏的草丛 | `{"count":20,"along":[[15,85],[50,76],[85,85]],"variation":0.6}` | 把第一点沿引导线等距摆放，引导线本身不落笔 |

一次只选 `center`、`step`、`along`、`to` 其中一种。坐标使用调用时的单位，旋转和等距计算在像素空间完成。沿线排列时，各笔默认朝向一致。加 `"follow":true` 可让笔触跟随引导线转弯，适合画羽毛和叶脉。

旋转、平移和沿线排列时，`variation` 在 0 到 1 之间，默认 0。数值越大，角度和大小变化越明显。第一笔保留原来的大小和角度，后续笔触围绕各自起点变化。默认 `seed` 为 0，换一个非负整数即可换一组变化。叶片和叶脉共用起点与重复参数时，两层会一起转动、缩放。

每组可重复 2 到 128 笔。单次调用最多提交 128 条输入，展开后最多 256 笔，重复部分最多 100 万个采样点。若中心线越界，整组都不会落笔，错误信息会指出第几条输入的第几笔需要调整。笔刷外沿超出画布时会裁切。

返回的 `stroke_count` 是展开后的总笔数。`strokes` 仍按输入顺序排列，每组只返回首笔起止点、总数 `count` 和末笔起止点 `last`。用 `preview_only` 可以在落笔前检查布局。

### 两条曲线之间的疏密

画有弧度的沙纹，先用 `points` 画第一笔，再把最后一笔的点写到 `repeat.to`。两笔用相同的点数，按同一方向列出，让转折处一一对应。下面一条输入画出 12 笔，靠近末笔更密。

```json
{
  "composition_id": "cmp_001",
  "strokes": [{
    "brush":"graphite", "grade":"4b", "tip":"fine",
    "width":0.55, "touch":"taper",
    "points":[[12,36],[38,13],[58,19],[87,42]],
    "repeat":{
      "count":12, "to":[[20,58],[38,76],[61,83],[87,61]],
      "bias":0.8, "variation":0.45, "seed":19
    }
  }]
}
```

![从左到右依次靠首笔密、等分、靠末笔密](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-spacing-960.png)

- `count` 包含首尾两笔。上图每组 14 笔，`bias` 从左到右为 -0.9、0、0.9。取值范围为 -1 到 1。默认 0 将对应点之间的距离等分。
- 使用 `to` 时，`variation` 只扰动中间各笔的位置，0 到 1，默认 0。固定 `repeat.seed` 可复现排列。要让线条本身也有变化，可在石墨笔上加 `flow`。
- 先用 3 笔检查中间那笔的走向，再增加数量。引导线相交或两端反向时，中间线可能交叉。若相邻点重合，整组会报错，检查对应点次序。若需要沿一条线排布各笔的起点，用 `along`。

[试笔参数](examples/graphite-spacing-960.json) · [沙纹](examples/graphite-spacing-dunes.json) · [银杏](examples/graphite-spacing-ginkgo.json) · [实验记录](graphite-plan.md#第二十二轮顺着轮廓控制疏密)

### 野花示例

在 720 × 720 画布上使用 `#FFF5DF` 底色，调用[野花示例参数](examples/meadow.json)。35 条输入生成 251 笔。花瓣和细纹共用旋转参数，三排草叶分别沿不同的曲线生长。

![野花与草丛](examples/meadow.png)

## 枝叶示例

在 720 × 720 画布上使用 `#FFF9EB` 底色，调用[完整参数](examples/branch.json)。同一组关键点用宽笔画叶片、细笔勾叶脉。果实和背景圆用闭合填色。

![枝叶与果实](examples/branch.png)
