# StorySeed · Gallery / 作品集

[English](../../README.md) · [中文](../../README.zh-CN.md) · [24 starters / 全部起稿](../starters.md)

## Meadow

![Wildflowers built in 35 steps / 野花绘制过程](meadow.gif)

[MP4 · 9 s](meadow.mp4) · [PNG · 720 × 720](../examples/meadow.png) · [JSON · 35 instructions](../examples/meadow.json)

[How to select a flower / 如何选中一朵花](../review-drawing.md#野花示例)

Create a project and a 720 × 720 composition with background `#FFF5DF`. Replace the sample `composition_id` in the JSON with the returned ID. Pass the JSON to `draw_curves` and use `export_composition` to save a PNG.

To reproduce the timelapse, send one entry of `strokes` at a time in order, exporting after each call. Play the 35 frames at 5 fps and hold the last one for two more seconds. One entry can repeat a brushstroke along a path. That’s how 35 entries produce 251 strokes.

新建工程和 720 × 720 画布，底色设为 `#FFF5DF`。把参数文件里的 `composition_id` 换成新画布 ID，交给 `draw_curves`，再用 `export_composition` 导出 PNG。要重现视频，按原顺序每次只传一项笔迹并导出一帧，每秒播放五帧，末帧多停两秒。试着把第一项的 `repeat.count` 从 24 改成 8，观察后排草叶的疏密变化。

## Sunrise / 日出

![Comic about a cat joining a sunrise trip / 带猫看日出](sunrise.png)

Pass this to `create_composition` in an open project. Change either line to write another ending. 在已打开的工程里调用以下起稿，替换右侧对白就能换个结局。

```json
{
  "name": "Sunrise",
  "starter": "comic",
  "starter_text": {
    "left": "Sunrise tomorrow?",
    "right": "Only if the cat comes."
  }
}
```

## Same paths, different paint / 同一路径，两种笔刷

| Wash · 淡彩 | Watercolor · 水彩 |
|:---:|:---:|
| ![Wash](../examples/poppies-wash.png) | ![Watercolor](../examples/poppies-watercolor.png) |

[Flower paths / 花卉笔迹](../examples/poppies.json) · [Brush settings / 笔刷设置](../draw-curves.md)

## Graphite / 石墨

| Before blending · 底稿 | After blending · 擦拭后 |
|:---:|:---:|
| [![Raven before blending](../examples/graphite-stump-control.png)](../examples/graphite-stump-control.json) | [![Raven after blending](../examples/graphite-stump-raven.png)](../examples/graphite-stump-raven.json) |

Select either image to inspect its stroke data. 点击任一幅渡鸦查看对应笔迹。
