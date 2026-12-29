# StorySeed 首版场景起稿

在已有项目里用 `create_composition` 新建画布。下面是一幅带两格分镜和中文对白的漫画。

```json
{"name":"等你","starter":"comic"}
```

用返回的 `composition_id` 调用 `get_canvas` 看图。还没有项目时先用 `create_project`，已有工程用 `open_project`。这 24 个起稿都能在免费版使用，每个起稿占一张画布。免费版单项目最多两张。图中的文案、日期和数值均为示例。

![两格漫画](examples/starters/comic.png)

## 直接换字

创建新稿时把要改的内容放进 `starter_text`。下面的请求会一起画好两格人物、猫和新对白。未指定的字段沿用原稿。

```json
{
  "name": "看日出",
  "starter": "comic",
  "starter_text": {
    "left": "周末要不要一起去看海边的日出？",
    "right": "好呀！记得叫上我和小猫。"
  }
}
```

![两格对白换成看日出](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-custom.png)

| 起稿 | 可直接替换的字段 | 实测改稿 |
|---|---|---|
| `comic` | `left`、`right` | [两格对白](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-custom.png) |
| `poster` | `series`、`title`、`date`、`event`、`venue`、`time` | [长标题音乐节海报](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/poster-custom.png) |
| `ui` | `clock`、`title`、`subtitle`、`route`、`summary`、`section`、`time1`、`stop1`、`time2`、`stop2`、`button` | [亲子徒步活动](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/ui-custom.png) |
| `map` | `title`、`subtitle`，站点和拐点另传 `starter_route` | [亲子观察路线](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/map-custom.png) |
| `education` | `title`、`subject`、`caption` 和[四项过程说明](#水循环教学插图) | [问题式标题](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/education-custom.png) |
| [标志](#品牌标志换画幅) `logo` | `name`、`tagline` | [迁飞](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-edit.png) |
| 包装 `product` | `name`、`flavor`、`caption` | [橙光](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-edit.png) · [双行瓶贴](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-custom.png) |
| 流程图 `diagram` | `title`、`subtitle`，节点另传 `starter_steps` | [候鸟记录](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-edit.png) |
| 数据图 `chart` | `title`、`subtitle`，数值另传 `starter_data` | [候鸟数量变化](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/chart-wide.png) |

标志的 `name` 和 `tagline`、漫画的 `left` 和 `right`、海报和手机界面的 `title`、教学图的 `title`、`caption` 和四项过程说明、商品包装的 `name` 和 `caption` 可排两行。过长时引擎尝试在标点附近断行，也可以在 JSON 字符串内写一次 `\n` 指定分行。流程图自动断行，其他字段保持单行。换画幅后字号会随内容区缩放。放不下时需要缩短文案或手动排版。创建失败不占用画布。

## 改配色和角色

先调用 `help`，传入 `{"starter":"comic","compact":true}`。返回结果包含设计尺寸、可替换的文字、颜色和角色默认值。只需选取想改的字段。空对象表示该起稿没有这类快捷设置。完整步骤较长时，简版查询可以减少模型读入的内容。

下面是给 `create_composition` 的请求。人物外套和狐狸毛色在两格共用，每格的动作、表情和位置都可单独调整。

```json
{
  "name": "翻过一座山",
  "starter": "comic",
  "starter_text": {
    "left": "今天是你第一次上山，走这么远的路会不会累呀？",
    "right": "才不会呢！\n我还想再陪你翻过一座山！"
  },
  "starter_colors": {
    "coat": "#7D448E",
    "fur": "#E26C33",
    "left_sky": "#B2DBC8",
    "right_sky": "#FFDC86",
    "ground": "#95BB84"
  },
  "starter_figures": {
    "left_person": {
      "pose": "stride",
      "bounds": [
        5,
        33,
        33,
        93
      ]
    },
    "right_person": {
      "pose": "jump",
      "expression": "closed",
      "mirror": true,
      "bounds": [
        52,
        34,
        80,
        92
      ]
    },
    "left_pet": {
      "subject": "fox",
      "expression": "surprised"
    },
    "right_pet": {
      "subject": "fox",
      "expression": "smile",
      "bounds": [
        77,
        48,
        96,
        92
      ]
    }
  }
}
```

![两格登山漫画](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-edit.png)

- 人物用 `left_person`、`right_person`，动作 `pose` 可选 `stand`、`wave`、`stride`、`jump`。宠物用 `left_pet`、`right_pet`，可选 `subject` 为 `cat` 或 `fox`，目前只有坐姿。换宠物不会自动换毛色，想保持同一只宠物就同时改两格。
- 表情 `expression` 可选 `smile`、`closed`、`surprised`。用 `mirror` 水平翻转。`starter_figures` 的 `bounds` 始终按 **960 × 540 原稿**的整页百分比指定左、上、右、下边界。第一格限制在 `[3,32,48,94]`，第二格限制在 `[51,32,97,94]`。换画幅后每个角色的定位框宽高至少各 32 像素。
- `starter_colors` 的值用 `#RRGGBB`。共 20 类可直接改色，包括上述 9 类文字起稿，以及 `figure`、`architecture`、`landscape`、`game`、`ink_wash`、`oil`、`solids`、`interior`、`transport`、`portrait` 和 `food`。先查各自字段，例如 `transport` 的 `body` 控制车身，`food` 的 `rim` 控制碗边。
- 这些选项在新建画布时生效。对已有作品，先保留原稿，在另一张画布试改。把同样的 `starter`、尺寸、`background` 和修改字段交给完整 `help` 可取得对应的 `canvas` 和 `steps`。需要更多自由度时使用下面的分步方法。

### 一套候鸟观察活动物料

| 活动海报 | 预约界面 |
|---|---|
| ![灯塔夜观](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/poster-edit.png) | ![自然课预约](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/ui-edit.png) |

| 活动标志 | 观察流程 | 另一个包装改稿 |
|---|---|---|
| ![迁飞](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-edit.png) | ![记录候鸟](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-edit.png) | ![橙光](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-edit.png) |

[十七份改稿参数](examples/starter-edits.json)按场景名分组。取其中一个对象，加上对应的 `starter` 和自定的 `name` 后传给 `create_composition`。例如选 `poster` 时，背景色和 `shadow` 一起改能让海面暗部与底色衔接。界面仅为静态展示。

## 人物动作排布

在已有项目里调用 `create_composition`。例如，给同一位蓝衣人物画一组动作，最后两个动作水平翻转。

```json
{
  "name": "雪地热身",
  "starter": "figure",
  "width": 900,
  "height": 720,
  "starter_colors": {"coat": "#34588D"},
  "starter_poses": [
    "stand", "wave", "stride", "jump",
    {"pose": "stride", "mirror": true},
    {"pose": "wave", "mirror": true, "expression": "closed"}
  ]
}
```

![六个热身动作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/figure-six.png)

- `starter_poses` 可以给 1～6 个动作，按从左到右、从上到下的顺序排列。站立用 `stand`，挥手用 `wave`，迈步用 `stride`，跳跃用 `jump`。允许重复。省略时各画一个。
- 需要单独改一个人物时，把动作名写成对象，例如 `{"pose":"jump","expression":"surprised","color":"#CA4F40","skin":"#AA6446"}`。表情支持 `smile`、`closed`、`surprised`。服装颜色 `color` 优先于全局外套色 `starter_colors.coat`，`skin` 控制肤色。颜色均为 `#RRGGBB`。
- 还可以改底色 `background`，以及 `starter_colors` 中的圆形背景 `halo`、装饰 `spark` 和脚下投影 `shadow`。同一页的人物等比缩放，每排按鞋底对齐，跳跃时鞋底高出地面约一个人物定位框高度的 15%。
- 去掉 `name`，加上 `"compact":true` 传给 `help`。返回的 `figure_layout` 给出行列数、定位框边长 `side` 和每个人脚下的地面中心坐标 `ground`，单位为像素。完整帮助包含可逐人修改的 `draw_figure` 指令。

下图使用[改稿参数](examples/starter-edits.json)里的 `figure` 配色与动作。这是静态动作展示，人物之间不做接触或互动。原来的[头身比例练习](examples/figure-poses.json)仍可单独回放。

![横版人物动作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/figure-wide.png)

| 方形 | 竖版 |
|---|---|
| ![方形动作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/figure-square.png) | ![竖版动作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/figure-tall.png) |

## 雪山木屋换画幅

在项目中调用 `create_composition`。例如，把三层木屋放在右侧，给左边的雪山留出空间。

```json
{
  "name": "雪线上的旅舍",
  "starter": "architecture",
  "width": 960,
  "height": 640,
  "starter_floors": 3,
  "starter_anchor": "right",
  "starter_colors": {"timber": "#327E78", "shade": "#255D62", "door": "#C43F32"}
}
```

![三层木屋靠右](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/architecture-three.png)

- `starter_floors` 选 1、2 或 3 层，默认为 1 层。带圆窗的三角屋顶独立于楼层。底层中间是入口，每加一层就增加一排三扇窗。
- `starter_anchor` 可选 `left`、`center`（默认）或 `right`。小路跟随门槛，窄画幅会缩短横移距离，确保屋檐完整入画。
- 用 `background` 改天空，用 `starter_colors` 改 17 项配色。把上面的参数去掉 `name`，加上 `"compact": true` 传给 `help` 可查颜色字段和 `architecture_layout`。其中 `cabin` 是含屋顶的左上角坐标、宽和高，`doorstep` 是门槛底边中心坐标，`floor_height` 是单层高度，单位均为像素。

下面是[改稿参数](examples/starter-edits.json)中 `architecture` 的二层木屋夜景。当前支持正面木屋，原来的[山间小屋线稿](examples/cabin.json)可单独用 `draw_scene` 回放。

![横版雪山木屋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/architecture-wide.png)

| 方形 | 竖版 |
|---|---|
| ![方形木屋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/architecture-square.png) | ![竖版木屋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/architecture-tall.png) |

## 山湖风景换画幅

在项目中调用 `create_composition`，可以让帆船靠左，给右侧的夕阳和倒影留出空间。下面这张图把地平线放在距画顶 58% 的位置。

```json
{
  "name": "湖上归帆",
  "starter": "landscape",
  "width": 960,
  "height": 540,
  "starter_horizon": 58,
  "starter_anchor": "left",
  "starter_colors": {"jib": "#F36B41"}
}
```

- `starter_horizon` 取 35～70 的整数。值越小湖面越大，省略时按宽高比在 51%～58% 之间自动取景。
- `starter_anchor` 可选 `left`、`center`（默认）或 `right`。移动帆船时倒影随船移动，太阳、山岸和水面高光保持原位。
- 用 `background` 改天空底色，用 `starter_colors` 改太阳、三层山、松岸、湖面和帆船等 18 项颜色。将相同参数去掉 `name`，加上 `"compact": true` 传给 `help`，即可查看配色字段和 `landscape_layout`。其中 `horizon_y` 是岸线距画顶的像素数，`sun` 为圆心坐标和半径，`boat` 为包含倒影的左上角坐标、宽和高，单位均为像素。

下图使用[改稿参数](examples/starter-edits.json)中 `landscape` 的晨光配色和自动地平线。山脊随画幅延展，太阳保持正圆，船身和帆等比缩放。当前题材固定为山湖帆船。

![晨光中的山湖与帆船](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/landscape-wide.png)

| 方形 | 竖版 |
|---|---|
| ![方形山湖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/landscape-square.png) | ![竖版山湖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/landscape-tall.png) |

## 浮岛游戏场景

在已有项目中调用 `create_composition`。下面的示例把小旅人放在第二座浮岛上，另外三座各有一颗宝石。

```json
{
  "name": "月桥上的旅人",
  "starter": "game",
  "width": 960,
  "height": 540,
  "starter_platform": 2
}
```

![默认配色，第一座浮岛](examples/starters/game.png)

上图为默认画幅、第一座浮岛。下图在示例参数上应用了[改稿参数](examples/starter-edits.json)里 `game` 的配色，包括天空底色 `background`，旅人站在第二座浮岛。

![横版城堡和浮岛](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/game-wide.png)

| 方形 720 × 720 | 竖版 540 × 960 |
|---|---|
| ![方形浮岛](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/game-square.png) | ![竖版浮岛](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/game-tall.png) |

- 默认画布为 800 × 480。宽高比达到 1.2 时，四座浮岛从左到右逐级升高。较窄的画幅中，路线从左下角折返向上，第二座岛上的旅人转向左边。生成 4K 竖版时，用 `"resolution":"4k","portrait":true` 替换宽高。
- `starter_platform` 按从低到高的顺序取 1 至 4，省略时选 1。换站位会把原位置的旅人换成宝石。可用 `starter_colors` 调整帽衫 `hood`、围巾 `scarf`、宝石 `gem`、草面 `grass` 和城堡灯光 `lights` 等颜色。
- 去掉 `name`，用相同参数调用 `help` 并添加 `"compact":true`。`game_layout.landings` 按编号给出四个草面中心的像素坐标 `[x,y]`，`platform_width` 是草面宽度，`pixel` 是角色每格的设计像素尺寸，`climb` 表示是否折返向上。
- 完整帮助按天空、城堡湖面、浮岛、角色与宝石返回四组可编辑指令。当前输出是静态场景插画，平台数量固定，未模拟跳跃物理或碰撞。

## 窗边客厅换画幅

在已有项目中调用 `create_composition`。以下示例只改窗外的六种颜色，保留屋里的日间配色。

```json
{
  "name": "窗边午睡",
  "starter": "interior",
  "width": 960,
  "height": 540,
  "starter_colors": {
    "sky": "#534F91", "sun": "#FFE2A3", "peaks": "#AD6C91",
    "hills": "#674976", "pines": "#302D57", "lake": "#D37D87"
  }
}
```

要让屋内也带上晚霞的色调，用[完整改稿参数](examples/starter-edits.json)里的 `interior` 一组替换上面的配色，同时带上 `background`。下图用同一组配色绘制。

![傍晚的客厅](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/interior-wide.png)

| 方形 720 × 720 | 竖版 540 × 960 |
|---|---|
| ![方形客厅](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/interior-square.png) | ![竖版客厅](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/interior-tall.png) |

- 默认尺寸为 900 × 640。宽高比达到 1.25 时挂画和吊灯并排，低于 1.25 时挂画移到灯下。窗景随窗框延展，盆栽和边几按沙发两侧的可用空间缩放。生成 4K 竖版时，用 `"resolution":"4k","portrait":true` 替代宽高。
- `background` 控制墙面，`floor`、`boards` 和 `shadow` 控制地板、板缝和家具投影。沙发可分别调整底座 `sofa`、靠背 `cushions`、扶手 `arms` 和坐垫 `seat`。猫身和尾巴分别用 `cat`、`tail`。
- 去掉 `name` 后把相同参数传给 `help`，加上 `"compact":true` 查看 `interior_layout`。其中 `window` 和 `sofa` 依次给出左、上、宽、高，`floor_y` 为地板上沿，`coffee_y` 为茶几脚落点，单位均为像素。`stacked` 表示挂画是否移到灯下。
- 完整帮助会返回六步可编辑指令。当前起稿固定为正面客厅，家具种类和视角固定。

## 山湖公路取景

在已有项目中调用 `create_composition`。车头朝右，选 `left` 能为前方的公路多留一点空间。

```json
{
  "name": "山湖公路",
  "starter": "transport",
  "width": 960,
  "height": 540,
  "starter_anchor": "left",
  "starter_colors": {"body": "#167B80", "stripe": "#50C4AD", "board": "#F89046"}
}
```

下图使用[完整的日落配色](examples/starter-edits.json)中 `transport` 一组参数。`background` 控制天空，`ridge`、`shade`、`hills` 分别对应山脊、山体暗面和近山。湖面和倒影用 `lake`、`ripples` 调整。

![日落时分的山湖公路](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/transport-wide.png)

| 方形 720 × 720 | 竖版 540 × 960 |
|---|---|
| ![方形山湖公路](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/transport-square.png) | ![竖版远帆](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/transport-tall.png) |

- 默认画幅为 960 × 600，车辆居中。可选 `left`、`center`、`right`。横向可移动距离受车底阴影限制，窄画幅下位置差异较小。
- 生成 4K 竖版时，将宽高替换为 `"resolution":"4k","portrait":true`。车身和轮胎等比缩放，山湖背景铺满画面。车顶上方的可见湖面足够宽时会出现一艘帆船。
- 将相同参数去掉 `name` 后传给 `help`，加上 `"compact":true` 可查看 `transport_layout`。`vehicle` 依次为车辆左边、顶边、宽、高的像素值，包含冲浪板，不含阴影。`road_top` 是路面上沿，`ground_y` 是轮胎落地线。完整帮助中，第一步绘制背景，第二步绘制车辆和阴影。
- 当前起稿只有这一款侧视旅行车，切换位置时车头方向保持不变。

## 人物近景取景

在已有项目里调用 `create_composition`。用 `starter_anchor` 选择人物靠左、居中或靠右。下面的横版给左侧留出介绍文字的位置。

```json
{
  "name": "人物介绍",
  "starter": "portrait",
  "starter_anchor": "right",
  "width": 960,
  "height": 540
}
```

`starter_anchor` 适用于人物近景、交通工具、风景画和建筑场景，取值为 `left`、`center`（默认）或 `right`。肩部左右没有余量时三种取景一致。五官和耳饰等比缩放，窄长画幅会裁去部分肩部边缘、延伸衣身和门襟。当前起稿使用同一张人像，人物朝向和表情固定。

`"starter":"portrait"` 选择人像题材，布尔值 `"portrait":true` 用于切换预设分辨率的方向。例如下面的 4K 竖版可直接创建。自定义宽高与预设二选一，尺寸范围与[海报](#海报和界面换画幅)相同。

```json
{"name":"竖版人物","starter":"portrait","resolution":"4k","portrait":true}
```

下图采用[人物配色](examples/starter-edits.json)中的 `portrait` 参数。可用 `starter_colors` 分别调整光圈 `halo`、头发 `hair`、发丝高光 `shine`、皮肤的亮中暗三色 `skin`、`shade`、`shadow`，以及 `lips`、`shirt`、`collar` 和 `gold`。

![人物靠右](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/portrait-wide.png)

| 方形 | 竖版 |
|---|---|
| ![方形人像](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/portrait-square.png) | ![竖版人像](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/portrait-tall.png) |

**加一段人物介绍**

1. 用同样的取景和尺寸调用 `help`，加上 `"compact":true`，查看 `portrait_layout.head` 和 `copy_area`。两者按左、上、宽、高返回像素范围。居中或侧边空间不足时 `copy_area` 为 `null`。
2. 在 960 × 540 靠右的示例中，把新画布的 `composition_id` 加到[介绍卡绘制参数](examples/portrait-card.json)中调用 `draw`。文字与饰线共六条指令，可用 `undo` 的 `steps:6` 一起撤销。其他画幅需按实际留白调整坐标和字号。

![虚构人物林岚的介绍卡](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/portrait-card.png)

## 品牌标志换画幅

在已有项目里调用 `create_composition`。最外层的 `name` 用来命名画布，印在图上的品牌名放在 `starter_text.name`。

```json
{
  "name": "观察社横版标志",
  "starter": "logo",
  "width": 960,
  "height": 540,
  "starter_text": {
    "name": "南湾候鸟观察社",
    "tagline": "SOUTH BAY   /   BIRD SOCIETY"
  }
}
```

宽高比达到 7∶5 时，飞鸟在左、文字在右。其他画幅把文字放在图标下方。默认画布为 640 × 640，支持与[海报](#海报和界面换画幅)相同的分辨率预设和自定义尺寸。下图使用[观察社配色](examples/logo-layout.json)，可分别改 `ink`、`wing`、`tip` 和 `sun`。

![南湾候鸟观察社横版标志](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-wide.png)

| 方形 | 竖版 |
|---|---|
| ![观察社方形](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-square.png) | ![观察社竖版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-tall.png) |

品牌名和标语各可排两行。引擎会调整字号，在需要时尝试换行。想指定断点可写一次 `\n`。连续英文单词不会从中间切开，放不下时需缩短或手动分行。省略字段会保留原文，传空字符串则隐藏该字段。只要图标时可用下面的参数。

```json
{"name":"飞鸟图标","starter":"logo","starter_text":{"name":"","tagline":""}}
```

| 长英文品牌名 | 仅图标 |
|---|---|
| ![英文自动换行](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-long.png) | ![飞鸟图标](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/logo-icon.png) |

用相同参数调用 `help` 并加上 `"compact":true`，可查看 `logo.layout`（`horizontal`、`stacked` 或 `icon`）和 `logo.icon`（图标的左、上、宽、高，单位为像素）。当前图形固定为飞鸟和太阳。需要不同图形时，用完整 `help` 的绘制步骤修改。

## 水循环教学插图

用 `education` 做一张水循环讲义。下面这份竖版示例把两个过程写成问题，其余两项沿用默认说明。

```json
{
  "name": "一滴水的旅行",
  "starter": "education",
  "width": 540,
  "height": 960,
  "starter_text": {
    "title": "一滴水的旅行",
    "evaporation": "蒸发\n海水受热后去了哪里？",
    "precipitation": "降水\n云里的水怎样回到地面？"
  }
}
```

图中 1 至 4 依次对应蒸发 `evaporation`、凝结 `condensation`、降水 `precipitation` 和径流 `runoff`。每项说明须非空，最多两行。`subject` 是右上角的单行学科名，`caption` 是页脚小结。用深色的 `starter_colors.ink` 保持白色编号清晰，另可改 `sun`、`water` 和 `river`。

宽高比至少为 5∶4 时说明排在右侧。高宽比至少为 3∶2 时说明在下方排成一列，其余画幅在下方排成两列。尺寸范围与[海报](#海报和界面换画幅)相同。用 `help` 加 `compact:true` 可查看 `education.layout`、编号顺序 `labels` 和插图像素范围 `diagram`（左、上、宽、高）。起稿只展示水循环中的一条地表回流路径。更换教学主题或增减箭头时需编辑完整步骤。

以下三幅图使用[同一份完整改稿](examples/starter-edits.json)中的 `education` 参数。

![一滴水的旅行横版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/education-wide.png)

| 方形 | 竖版 |
|---|---|
| ![两列说明](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/education-square.png) | ![单列说明](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/education-tall.png) |

## 商品包装换画幅

在已有项目中调用 `create_composition`。外层 `name` 是画布名，`starter_text.name` 是印在瓶贴上的品牌名。

```json
{
  "name": "金桔饮品横幅",
  "starter": "product",
  "width": 960,
  "height": 540,
  "starter_text": {
    "name": "青岚果园日晒金桔",
    "flavor": "K U M Q U A T",
    "caption": "海风与阳光的味道\n鲜榨金桔汁   /   250 mL"
  }
}
```

以下三张图还使用了[同一套瓶身和背景配色](examples/product-layout.json)。把上面的宽高替换成 `"resolution":"4k","portrait":true` 即可做竖版，省略尺寸则使用 720 × 720 的方形画布。

![青岚果园横版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-wide.png)

| 方形 | 竖版 |
|---|---|
| ![青岚果园方形](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-square.png) | ![青岚果园竖版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/product-tall.png) |

- 长边达到短边的 1.25 倍时，瓶贴上的品牌名还会出现在横版左侧或竖版上方。两处使用相同的分行。较接近方形的画幅以瓶身为中心，说明文字放在下方。
- `name` 和 `caption` 最多两行，可输入一次 `\n` 指定断行。口味 `flavor` 保持单行。英文品牌建议在词间留空格。若瓶贴放不下，请缩短文字。增大输出分辨率不会增加瓶贴的相对宽度。
- 通过 `starter_colors` 修改瓶身 `bottle`、瓶贴 `label`、文字和瓶盖 `ink`、图标 `seal`、叶片和口味字色 `leaf`。画面为瓶装柑橘饮品的正面展示稿。

## 给汤面换配料

在已有项目中把下方参数交给 `create_composition`。要先看菜单，用 `help` 查询 `{"starter":"food","compact":true}`。

```json
{
  "name": "香菇番茄面",
  "starter": "food",
  "width": 960,
  "height": 540,
  "starter_toppings": ["mushroom", "tomato", "corn", "tofu", "scallion", "egg"],
  "starter_colors": {"rim":"#344978","broth":"#D28336","noodles":"#FFE99F","chopsticks":"#84382E"},
  "background": "#367878"
}
```

![香菇番茄面横版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/food-wide.png)

| 方形 | 竖版 |
|---|---|
| ![方形汤面](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/food-square.png) | ![竖版汤面](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/food-tall.png) |

- 可选溏心蛋 `egg`、叉烧 `pork`、葱花 `scallion`、海苔 `nori`、香菇 `mushroom`、玉米 `corn`、番茄 `tomato` 和豆腐 `tofu`。省略列表使用默认搭配，传 `[]` 去掉所有配料。最多六份，双份蛋写成 `["egg","egg"]`。
- 单份居中，多份按列表顺时针排列。份数相同时只改一项，其余位置保持不变。每份配料有独立绘制步骤。用相同参数查询 `help`，去掉 `name`，可取回完整步骤。`food.bowl` 和 `food.portions` 用像素表示圆心横坐标、纵坐标和半径。
- 默认 720 × 720。长边达到短边的 1.4 倍时，筷子和蘸碟移到右侧或下方。可用 `"resolution":"4k","portrait":true` 替代宽高。用 `rim` 同时调整碗碟边色，`broth`、`noodles`、`chopsticks` 分别控制汤、面和筷身。当前只支持俯视汤面。

## 按站点绘制路线示意图

**示意图只表示经过顺序和相对位置，不能用于导航。** 示例地点均为虚构。创建项目后，把下面的请求传给 `create_composition`。只给站名时，引擎按顺序编号，依据可用空间排成一排、一列或折返的两排、两列。

```json
{
  "name": "自然观察路线",
  "starter": "map",
  "width": 720,
  "height": 720,
  "starter_route": [
    "海岸自然教育中心", "古渡口", "观潮亭", "红树林木栈道", "候鸟迁徙观察平台",
    "灯塔", "旧码头", "潮间带研究站", "海湾书屋", "北门"
  ]
}
```

![自动排布十个站名](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/map-auto.png)

要控制路线形状，把每站写成 `[站名, x, y]`。绘图区左上角为 `[0,0]`，右下角为 `[100,100]`，不包括标题、图例和预留边距。两站间可插入任意方向的拐点 `[x,y]`，拐点不占站号。相邻点以直线相连，换画幅后仍按百分比定位。

```json
{
  "name": "海岸观鸟",
  "starter": "map",
  "width": 960,
  "height": 540,
  "starter_text": {"title":"海岸观鸟步道","subtitle":"COAST WALK   /   06"},
  "starter_route": [
    ["游客中心",5,82], [21,82], ["芦苇长廊",21,50], [37,50],
    ["潮汐观察平台",37,17], [57,17], ["旧灯塔",57,53],
    [71,53], ["白鹭湾",71,80], [92,80], ["北堤出口",92,24]
  ],
  "starter_colors": {"ink":"#153951","route":"#D64D2D","park":"#C8D6BC","water":"#A3D4D2"}
}
```

![六站五拐点](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/map-wide.png)

| 方形 720 × 720 | 竖版 540 × 960 |
|---|---|
| ![方形路线](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/map-square.png) | ![竖版路线](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/map-tall.png) |

- 一条路线接受 2 至 10 站，含拐点最多 32 个点，首尾必须为站点。两种写法不可混用。站名须非空且为单行，最多 256 个 UTF-8 字节。可用 `"resolution":"4k","portrait":true` 替代宽高，尺寸限制与[海报](#海报和界面换画幅)相同。
- 省略 `starter_route` 会画松溪公园。自定义路线使用装饰纹样，`park` 和 `water` 控制两角的线色。用 `ink` 改标题栏、站名和普通站点，`route` 改线路和终点。
- 去掉 `name`，加上 `"compact":true` 调用 `help`。查看 `map.sample`、`map.automatic` 和站数 `map.stops`。`map.plot_px` 按像素给出绘图区左边、上边、宽度和高度。完整帮助返回可回放的绘制步骤。
- 引擎会尝试挪动标签、分成两行或减小字号。站点过近、线路穿过其他站点或标签仍放不下时，缩短站名、拉开站距、移动拐点或调整画幅比例再试。请用 `get_canvas` 检查交叉线路的阅读顺序。

## 按步骤绘制流程图

在已有项目里用 `create_composition` 传入有序列表。每个节点可以只写名称，也可以用 `title` 和 `detail` 加上说明。下例混用两种写法。

```json
{
  "name": "插画交付",
  "starter": "diagram",
  "width": 900,
  "height": 630,
  "starter_steps": [
    "明确本次作品的主题和读者",
    {"title": "绘制初稿", "detail": "先确定明暗关系和主体位置"},
    "校对文案与图形",
    "复核并导出",
    "归档"
  ]
}
```

![长标题自动分行](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-long.png)

用 `starter_text.title` 改整页标题，`starter_text.subtitle` 写副标题。用 `starter_colors` 的 `ink` 改首节点、标题和箭头，`accent` 改中间节点和副标题，`highlight` 改末节点。卡片内部文字固定为浅色，建议搭配深色。

[候鸟记录的六步参数](examples/starter-edits.json)在下图保持一致。多行时第一行从左往右，沿箭头向下后反向阅读。单列从上往下读。可将宽高替换为 `"resolution":"4k","portrait":true`，尺寸限制与[海报](#海报和界面换画幅)相同。

| 横版 960 × 540 | 方形 720 × 720 | 竖版 540 × 960 |
|---|---|---|
| ![横版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-edit.png) | ![方形](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-square.png) | ![竖版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/diagram-tall.png) |

- `starter_steps` 接受 2 至 10 步。省略时使用四步插画示例。每个文本字段最多 512 个 UTF-8 字节，输入时不要插入换行。引擎按可用宽高试排一到两行，放不下时请缩短文案、拆图或换比例。
- 去掉 `name` 并加上 `"compact":true` 调用 `help`，查看 `diagram.rows`、`columns`、`reading` 和 `sample`。完整帮助里的 `steps` 是绘制指令，输入流程节点用 `starter_steps`。
- 目前自动排版只连接相邻步骤。旧的 `step1`、`detail1` 等字段改用节点列表，`feedback` 不再自动生成。需要回退箭头时可参考[带回路的可编辑画稿](examples/diagram-loop.json)，用其中的 `canvas` 加上名称创建空白画布，再替换 `YOUR_ID` 回放 `steps`。

## 按数据绘制图表

把下面的请求传给 `create_composition`。示例使用虚构的观鸟记录，换成自己的数据时也请更新标题、比较周期和单位。

```json
{
  "name": "湿地周报",
  "starter": "chart",
  "starter_text": {
    "title": "六处湿地的候鸟数量变化",
    "subtitle": "较上周增减  /  单位：只  /  演示数据"
  },
  "starter_data": [
    ["东滩", 18], ["盐田", -6], ["北湾", 0],
    ["芦苇荡", 24], ["沙洲", 12], ["南堤", -3]
  ],
  "starter_colors": {"bars": "#65CEC1", "negative": "#FF927B", "highlight": "#FFCB72"}
}
```

![正负数共用零线，北湾只显示数字零](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/chart-wide.png)

每张图接受一个系列，按顺序传 1 至 12 对 `[标签, 数值]`。数值用 JSON 数字，支持零、正负整数和小数，非零绝对值范围为 1e-9 至 1e12。省略 `starter_data` 会画示例数据，传空数组或 null 会报错。传入数据后默认标题为“数据对比”，副标题留空。标题和分类标签都要用非空单行文字。

横版和方形优先画竖柱。标签或数值排不下时改用横条，竖版直接用横条。零值只显示数字。唯一的正数最大值用 `highlight`，并列最高沿用 `bars`。负数用 `negative`。可另改 `ink`、`labels` 和 `grid`。尺寸范围与[海报](#海报和界面换画幅)相同。

| 方形 720 × 720 | 竖版 540 × 960 | 12 项长标签 |
|---|---|---|
| ![方形柱状图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/chart-square.png) | ![竖版条形图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/chart-tall.png) | ![横条长标签](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/chart-long.png) |

核对前可把请求去掉 `name`，加上 `"compact":true` 传给 `help`。查看 `chart.sample` 是否为 false、`chart.layout` 的方向和 `chart.ticks` 的刻度。`chart.subpixel_rows_1based` 列出不足一像素的非零项，序号从 1 开始。差距过大时建议分图，过长的标签可缩写。换数据时重新起稿，已生成的图保留文字、线段和矩形绘制指令。

## 双格漫画换画幅

给前面的登山漫画加上宽高即可换画幅。横版左右读，竖版和正方形上下读。`left` 始终是第一格，`right` 是第二格。下面的简短示例只改对白和两只宠物。

```json
{
  "name": "登山竖版",
  "starter": "comic",
  "width": 540,
  "height": 960,
  "starter_text": {"left":"走这么远会累吗？","right":"才不会呢！\n我还想再翻过一座山！"},
  "starter_figures": {"left_pet":{"subject":"fox"},"right_pet":{"subject":"fox"}}
}
```

也可以去掉宽高，换成 `"resolution":"4k","portrait":true`。自定义尺寸范围与海报相同。下图沿用[完整登山改稿](examples/starter-edits.json)的动作、位置、文案和配色。第一句在方形稿上可以排成一行，第二句的手动换行保留。

| [横版原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-edit.png) | 方形 | 竖版 |
|---|---|---|
| ![左右读](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-edit.png) | ![方形上下读](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-square.png) | ![竖版上下读](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/comic-tall.png) |

把相同参数去掉 `name` 传给 `help`，可在创建前检查排版。引擎根据动作、镜像和笔迹范围估算占位，在同一格内分开人物与宠物，并避让气泡和爱心。发生挪位时，`adjusted_figures` 列出移动的角色。位置冲突无法消除时，缩小定位框或把两者分开。创建失败不占用画布。

完整 `help` 的 `steps` 中，`draw_figure.bounds` 已换算成**输出画布**的整页百分比。直接重放即可，勿将这些坐标填回 `starter_figures`。自动避让按矩形估算，手动编辑步骤后请用 `get_canvas` 检查结果。

## 海报和界面换画幅

用 `create_composition` 新建同一场活动的横版海报和方形预约界面。两张图可放在同一个免费项目中。

```json
{"name":"横版海报","starter":"poster","resolution":"2k","starter_text":{"title":"海风里的第一堂课\n候鸟迁徙与灯塔夜观"}}
```

```json
{"name":"方形预约页","starter":"ui","width":1080,"height":1080,"starter_text":{"title":"跟着自然向导去海边，在灯塔下记录秋天的第一群候鸟"}}
```

要做竖版，使用 `"resolution":"4k","portrait":true`。预设和自定义宽高二选一，自定义尺寸直接按宽高决定方向。每边 320 至 8192 像素，长边最多为短边的 2.5 倍。不传尺寸沿用原稿。文字先在原设计的区域内换行，调整尺寸后小字可能难读，建议检查原图。

以下六张另用了[活动改稿中的配色、背景和完整文案](examples/starter-edits.json)。宽海报将文字和插画分栏。界面随可用空间改排行程，方形稿把按钮放在两栏下方。

| 画幅 | 活动海报 | 预约界面 |
|---|---|---|
| 960 × 540 | ![横版海报](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/poster-wide.png) | ![横版预约页](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/ui-wide.png) |
| 720 × 720 | ![方形海报](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/poster-square.png) | ![方形预约页](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/ui-square.png) |
| 540 × 960 | ![竖版海报](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/poster-tall.png) | ![竖版预约页](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/starters/ui-tall.png) |

## 修改构图和绘制步骤

1. 调用 `help`，传入 `{"starter":"comic"}`。无需先建项目，查询不占画布。它会返回画布参数 `canvas` 和有序绘制步骤 `steps`。复杂画稿的步骤较长，直接看效果用上方的起稿方式即可。
2. 给 `canvas` 加一个 `name`，用它调用 `create_composition` 建空白画布。此处省略 `starter`，避免把画面画两遍。
3. 在第一步的 `arguments.commands` 里找到两条 `text`，把对白改成“要出发吗？”和“走吧！”。后续 `draw_figure` 步骤可改人物姿势、衣服颜色和角色位置。
4. 按顺序调用各步的 `tool`，参数使用该步的 `arguments`，每步都要将 `YOUR_ID` 换成新画布 ID。用 `get_canvas` 查看，长句需要自行调整字号和气泡。
5. 调用 `save_project` 保存修改，用 `export_composition` 指定 `composition_id` 和 `filename`（如 `comic.png`）。工程保留实际绘制指令，想改文字后重排，另存修改过的步骤。

## 场景索引

表中每幅图都由本地 MCP 原生绘制。除 `figure`、`architecture`、`landscape`、`game`、`interior`、`transport`、`portrait`、`logo`、`education`、`product`、`food`、`map`、`diagram`、`chart`、`comic`、`poster` 和 `ui` 外，起稿使用设计尺寸，省略 `width`、`height`、`resolution` 和 `portrait`。可以指定 `background`，但前景可能覆盖底色。

| 品牌标志 `logo` | 移动界面 `ui` | 活动海报 `poster` |
|---|---|---|
| ![飞渚](examples/starters/logo.png) | ![徒步路线](examples/starters/ui.png) | ![海岸音乐会](examples/starters/poster.png) |

| 流程图 `diagram` | 数据图 `chart` | 商品包装 `product` |
|---|---|---|
| ![插画流程](examples/starters/diagram.png) | ![示例柱状图](examples/starters/chart.png) | ![柑橘饮品](examples/starters/product.png) |

| 游戏场景 `game` | 人物动作 `figure` | 动物插画 `animal` |
|---|---|---|
| ![城堡](examples/starters/game.png) | ![四种动作](examples/starters/figure.png) | ![狐狸](examples/starters/animal.png) |

| 山水意境 `ink_wash` | 油画式笔触 `oil` | 水彩花卉 `watercolor` |
|---|---|---|
| ![独钓](examples/starters/ink_wash.png) | ![帆船](examples/starters/oil.png) | ![花卉](examples/starters/watercolor.png) |

| 石墨素描 `graphite` | 静物 `still_life` | 风景 `landscape` |
|---|---|---|
| ![银杏](examples/starters/graphite.png) | ![水果](examples/starters/still_life.png) | ![日落](examples/starters/landscape.png) |

| 雪山木屋 `architecture` | 几何体 `solids` | 双格漫画 `comic` |
|---|---|---|
| ![山间小屋](examples/starters/architecture.png) | ![几何体](examples/starters/solids.png) | ![等你](examples/starters/comic.png) |

## 新增六类场景

| 室内 `interior` | 交通工具 `transport` | 人物近景 `portrait` |
|---|---|---|
| ![窗边午睡](examples/starters/interior.png) | ![山湖公路](examples/starters/transport.png) | ![金色耳坠](examples/starters/portrait.png) |

| 食物 `food` | 地图 `map` | 教学插图 `education` |
|---|---|---|
| ![溏心蛋拉面](examples/starters/food.png) | ![松溪公园步行路线](examples/starters/map.png) | ![水的循环](examples/starters/education.png) |

直接传 `{"name":"窗边午睡","starter":"interior"}` 即可创建客厅。[人物近景](#人物近景取景)默认使用 640 × 760 画布。地图使用虚构地点，不能用于导航。[换路线](#按站点绘制路线示意图)时按经过顺序传站点。教学图简化了水循环，只展示一条地表回流路径。

## 超出示例范围时

- 先定画幅。自定义 2K、4K、8K 可用空白画布，例如 `{"name":"新海报","resolution":"4k","portrait":true}`。像素坐标、字号和线宽需要按新布局重新计算。
- 精确文字、几何、箭头和图形用 `draw`。多系列图表需要自行安排比例、标签和坐标轴。图标和游戏场景输出为静态图，界面按钮没有交互。
- [画场景](draw-scene.md)可按相对位置安排建筑和几何体。[画人物](draw-figure.md)可调整关节、表情和姿势。[自由笔迹](draw-curves.md)可画曲线、明暗、毛发、水彩和石墨。
- 多工具按从远到近的顺序叠画。用 `inspect_canvas` 核对边界、层和命令数，用[局部检查](review-drawing.md)检查支持的笔迹。多步起稿一次撤销只回退末组，重开工程后不要依赖原撤销栈。

