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

![两格对白换成看日出](examples/starters/comic-custom.png)

| 起稿 | 可直接替换的字段 | 实测改稿 |
|---|---|---|
| `comic` | `left`、`right` | [两格对白](examples/starters/comic-custom.png) |
| `poster` | `series`、`title`、`date`、`event`、`venue`、`time` | [长标题音乐节海报](examples/starters/poster-custom.png) |
| `ui` | `clock`、`title`、`subtitle`、`route`、`summary`、`section`、`time1`、`stop1`、`time2`、`stop2`、`button` | [亲子徒步活动](examples/starters/ui-custom.png) |
| `map` | `title`、`subtitle` | [亲子观察路线](examples/starters/map-custom.png) |
| `education` | `title`、`subject`、`caption` | [问题式标题](examples/starters/education-custom.png) |
| 标志 `logo` | `name`、`tagline` | [迁飞](examples/starters/logo-edit.png) |
| 包装 `product` | `name`、`flavor`、`caption` | [橙光](examples/starters/product-edit.png) |
| 流程图 `diagram` | `title`、`subtitle`、`step1` 至 `step4`、`detail1` 至 `detail4`、`feedback` | [候鸟记录](examples/starters/diagram-edit.png) |

漫画的 `left` 和 `right`、海报和手机界面的 `title`、教学图的 `caption` 可排两行。过长时引擎尝试在标点附近断行，也可以在 JSON 字符串内写一次 `\n` 指定分行。其他字段保持单行。字号最低 14 像素，放不下时需要缩短文案或手动排版。创建失败不占用画布。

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

![两格登山漫画](examples/starters/comic-edit.png)

- 人物用 `left_person`、`right_person`，动作 `pose` 可选 `stand`、`wave`、`stride`、`jump`。宠物用 `left_pet`、`right_pet`，可选 `subject` 为 `cat` 或 `fox`，目前只有坐姿。换宠物不会自动换毛色，想保持同一只宠物就同时改两格。
- 表情 `expression` 可选 `smile`、`closed`、`surprised`。用 `mirror` 水平翻转。位置 `bounds` 是整页百分比的左、上、右、下边界。左格限制在 `[3,32,48,94]`，右格限制在 `[51,32,97,94]`，宽高至少各 32 像素。位置校验给气泡留出空间，仍需用 `get_canvas` 看看人物和宠物有没有互相遮挡。
- `starter_colors` 的值用 `#RRGGBB`。共 17 类可直接改色，包括上述 8 类文字起稿，以及 `chart`、`game`、`ink_wash`、`oil`、`solids`、`interior`、`transport`、`portrait` 和 `food`。先查各自字段，例如 `transport` 的 `body` 控制车身，`food` 的 `rim` 控制碗边。
- 这些选项在新建画布时生效。对已有作品，先保留原稿，在另一张画布试改。把同样的 `starter` 和修改字段交给完整 `help` 可取得已应用修改的 `steps`。自行指定的 `background` 要在新画布上单独设置。需要更多自由度时使用下面的分步方法。

### 一套候鸟观察活动物料

| 活动海报 | 预约界面 |
|---|---|
| ![灯塔夜观](examples/starters/poster-edit.png) | ![自然课预约](examples/starters/ui-edit.png) |

| 活动标志 | 观察流程 | 另一个包装改稿 |
|---|---|---|
| ![迁飞](examples/starters/logo-edit.png) | ![记录候鸟](examples/starters/diagram-edit.png) | ![橙光](examples/starters/product-edit.png) |

[六份改稿参数](examples/starter-edits.json)按场景名分组。取其中一个对象，加上对应的 `starter` 和自定的 `name` 后传给 `create_composition`。例如选 `poster` 时，背景色和 `shadow` 一起改能让海面暗部与底色衔接。界面仅为静态展示。

## 修改构图和绘制步骤

1. 调用 `help`，传入 `{"starter":"comic"}`。无需先建项目，查询不占画布。它会返回画布参数 `canvas` 和有序绘制步骤 `steps`。复杂画稿的步骤较长，直接看效果用上方的起稿方式即可。
2. 给 `canvas` 加一个 `name`，用它调用 `create_composition` 建空白画布。此处省略 `starter`，避免把画面画两遍。
3. 在第一步的 `arguments.commands` 里找到两条 `text`，把对白改成“要出发吗？”和“走吧！”。后续 `draw_figure` 步骤可改人物姿势、衣服颜色和角色位置。
4. 按顺序调用各步的 `tool`，参数使用该步的 `arguments`，每步都要将 `YOUR_ID` 换成新画布 ID。用 `get_canvas` 查看，长句需要自行调整字号和气泡。
5. 调用 `save_project` 保存修改，用 `export_composition` 指定 `composition_id` 和 `filename`（如 `comic.png`）。工程保留实际绘制指令，想改文字后重排，另存修改过的步骤。

## 场景索引

表中每幅图都由本地 MCP 原生绘制。直接起稿采用设计尺寸，省略 `width`、`height`、`resolution` 和 `portrait`。可以指定 `background`，但前景可能覆盖底色。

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

| 建筑线稿 `architecture` | 几何体 `solids` | 双格漫画 `comic` |
|---|---|---|
| ![山间小屋](examples/starters/architecture.png) | ![几何体](examples/starters/solids.png) | ![等你](examples/starters/comic.png) |

## 新增六类场景

| 室内 `interior` | 交通工具 `transport` | 人物近景 `portrait` |
|---|---|---|
| ![窗边午睡](examples/starters/interior.png) | ![山湖公路](examples/starters/transport.png) | ![金色耳坠](examples/starters/portrait.png) |

| 食物 `food` | 地图 `map` | 教学插图 `education` |
|---|---|---|
| ![溏心蛋拉面](examples/starters/food.png) | ![松溪公园步行路线](examples/starters/map.png) | ![水的循环](examples/starters/education.png) |

直接传 `{"name":"窗边午睡","starter":"interior"}` 即可创建客厅。要画竖版近景人物，用 `"starter":"portrait"`，省略布尔参数 `portrait`。地图使用虚构地点，不能用于导航。换路线时同步改线段、站点顺序和图例。教学图简化了水循环，只展示一条地表回流路径。

## 超出示例范围时

- 先定画幅。自定义 2K、4K、8K 可用空白画布，例如 `{"name":"新海报","resolution":"4k","portrait":true}`。像素坐标、字号和线宽需要按新布局重新计算。
- 精确文字、几何、箭头和图形用 `draw`。图表换数值时同时更新柱高、标签和坐标轴。图标和游戏场景输出为静态图，界面按钮没有交互。
- [画场景](draw-scene.md)可按相对位置安排建筑和几何体。[画人物](draw-figure.md)可调整关节、表情和姿势。[自由笔迹](draw-curves.md)可画曲线、明暗、毛发、水彩和石墨。
- 多工具按从远到近的顺序叠画。用 `inspect_canvas` 核对边界、层和命令数，用[局部检查](review-drawing.md)检查支持的笔迹。多步起稿一次撤销只回退末组，重开工程后不要依赖原撤销栈。

