# StorySeed 铅笔素描研发计划

历史实验图片按需加载。运行依赖旧图的对比脚本前，在完整克隆的仓库根目录执行 `python scripts/restore-previews.py`，已有文件会保留。

> 首版优先覆盖常见静态场景。专项研究停在第二十二轮，第一课待验。本文的逐课顺序只用于恢复素描专项后。跨场景开发、上线分工和下一步见[项目进度](PROGRESS.md)。

目标是让模型用少量指令控制真实可解释的笔迹。先在已确定边界的纸面上练习。每次只推进一课，保存原始指令、试画、对照和失败记录。工程测试通过后仍需评画。

## 当前开发阶段

StorySeed 目前没有存量用户，不要求向后兼容。优先考虑画质、模型调用的简洁性、性能和维护成本。可直接调整绘画指令、工程格式和渲染算法，无需为旧格式保留分支或迁移逻辑。改动时同步更新受影响的调用方、示例和文档。

历史画稿用于比较画质和性能。预期内的画面变化经对照评估后可更新测试基准，无需跨版本逐像素一致。仍要验证当前版本内的确定性回放、撤销重做、保存恢复、导出和高分辨率性能。

## 逐课验收

| 顺序 | 练习 | 进入下一课前要看到的结果 |
|---|---|---|
| 01 当前 · 石墨笔 | 在白纸上画长线、弧线、侧锋宽带和重叠色块 | 轻重变化连续，纸纹随纸固定，笔尖和侧锋有区别，轻叠能逐层加深。与真实铅笔试笔条对照 |
| 02 排线 | 平行、交叉、转折和弧面排线 | 顺形、有疏密节奏，换角度和尺寸仍干净，放大检查接笔和机械重复 |
| 03 明暗 | 九级灰阶与连续灰带，擦抹和提亮 | 相邻层次可辨，过渡无断带，暗部保留纸纹，提亮可控 |
| 04 球体 | 同一石膏球，改变光向和光源大小 | 明暗交界、反光与接触阴影协调，投影有远近虚实，亮面靠纸白成立 |
| 05 几何体 | 立方体、圆柱、圆锥分别过关 | 改视角后透视、截面、椭圆与受光一致 |
| 06 组合 | 三件石膏体，交换前后关系 | 遮挡、投影、反光和视觉重心成立，局部调整不破坏别处 |
| 07 静物 | 从白瓷杯开始，逐件练习水果、金属、玻璃、衬布 | 不靠文字也能分辨材质。能临摹新参考，也能按描述独立构图 |
| 08 写实试验 | 留出几张开发时没用过的静物照片 | 同尺寸看整体，再放大看笔迹。记录笔数、时间、人工修补量和换图表现 |

## 每课怎样评

1. 固定题目、纸幅和观察尺度，保留前一版。先看整张，再看原尺寸局部。请评画者在隐藏来源的情况下与同题专业作品比较，逐项写下差距。
2. 换一组未调过参数的路径、角度或题材，复查最弱的一项。单张精选图不能过关。
3. 原始指令可回放，允许局部调整。测试撤销、重做、保存恢复和导出。用 Cursor CLI 当前可用的低推理档做基础测试，记录实际模型、原始提示、调用次数与人工介入。单独记录小模型和自主调用工具的验证结果。
4. 对照、迁移、工程和模型实测分别记录。缺证据时保留待验状态，不用测试通过数替代画质评价。

长期保留学院派、商业插画、超写实三个目标。素描过关后再逐项进入色彩与商业创作，商业作品单独考察构图、设计与用途。若写实只能靠逐像素复制、逐图手调，或笔数开销大幅增加却没有可见提升，暂停该方向，保留可复用的观察和控笔方法。

## 01 试色记录 · 尚待评画

用 900 × 305 白纸运行[试色参数](examples/graphite-scale.json)。从左到右依次为 2H、HB、2B、6B，每档 30 笔，使用相同的局部路径和压力序列。由上到下逐渐减轻压力。

![四档石墨试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-scale.png)

对照 [Winsor & Newton Studio Collection 的试色图](https://cultpens.com/cdn/shop/files/884955064832-W_NSTUDIOCOLLECTIONPENCILGRAPHITEX6_GRAPHITESCALE_884955064832.jpg?v=1754917003&width=1000)。原图上排是 2H、HB、2B，6B 在下排中间。参考图没有提供压力记录和统一的采集条件，只作视觉参照。

- 首轮的 2H 重压区偏黑，宽笔白点太强。调整了硬度与深浅的关系，降低暗部纸纹反差，保留沿笔迹方向的细纹。
- 目前能区分四档软硬，[新旧笔迹与羽毛习作](draw-curves.md#石墨铅笔)可回放。6B 暗部仍有明显横纹，侧锋边缘偏规整，羽轴两侧的线条比较机械。

### 第二轮 · 转折与收笔

[30 笔对照](draw-curves.md#试笔对照)固定了笔宽、路径与压力。初版把侧锋急转处当成两个扁平的笔端，外缘出现缺口。新版补上转角扫过的区域，压力归零时逐渐缩窄接触范围。中间版本曾把所有轻压都处理成收笔，羽片间出现大片白缝。现已让轻压铺灰保留宽度。

| [初版试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-scale-v1.png) | [本轮试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-scale.png) |
|---|---|
| ![初版试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-scale-v1.png) | ![本轮试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-scale.png) |

在同一组 120 笔中，取最右侧 6B 重压区，像素范围为横向 735～844、纵向 58～82。红通道标准差从 30.1 降到 20.4，均值从 74.5 降到 71.3。说明该处明暗波动变小，整体略深，仍需直接观察纸纹。此数值仅用于追踪这一小块区域。

### 换一组动作检查

定下参数后参考 [The Pen Addict 的 Faber-Castell 9000 手写试笔](https://www.penaddict.com/blog/2017/4/27/faber-castell-9000-graphite-pencil-tin-set-review)，另画了往返短线与提笔练习。用 900 × 313 白纸运行[这 9 笔](examples/graphite-check.json)。三排依次是 HB、2B、6B。左列一笔来回折返，中间末端提笔，右列保持压力。

![另一组运笔练习](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-check.png)

原图未提供实际压力和笔宽，这里只对照运笔形态。模拟笔迹的间距和方向仍比较整齐。第二轮单笔内重叠处只取最重的一次接触，往返摩擦无法像分笔叠画那样逐渐加深。

### 第三轮 · 标杆核验与石墨堆积

先看样本能回答什么问题。每个外部样本记录出处、图号、媒介、纸笔条件和未知量。调过参数的参考不能再当独立盲评。数字模拟、轮廓图和经过擦抹的笔迹不进入原始石墨样本组。

| 来源 | 本轮用途 | 适用边界 |
|---|---|---|
| [Sousa 与 Buchanan 原论文](https://onlinelibrary.wiley.com/doi/10.1111/1467-8659.00386)，[图 21(a)，印刷页 42](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16) | 只取最左上方实物扫描，检查 4B、4H 与交叠区的相对深浅 | 下排是模拟，右邻是等值线图。图 21(b) 使用另一组笔和纸，不混入本组 |
| 同文[图 20 与第 8 节](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=15) | 上排实物试色可观察单层颗粒，作者注明实物以 150 dpi 扫描 | 图中等值线旁的数值不能直接作为往返涂画的压力或次数 |
| 上文商品色卡与个人试笔 | 辅助观察软硬变化、线条形态 | 无法据此推断每遍落粉量或专业画师水平 |
| [纸上石墨电极实验](https://pmc.ncbi.nlm.nih.gov/articles/PMC7841772/) | 排除出画质基准 | 图 3 的重复绘制实验测量电阻，电阻与画面灰度不能直接换算 |

图 21(a) 采用中等重量、中等纹理的纸，宽笔尖约 45°，先 4B 后 4H，两层都轻压摩擦数次。论文没有给出准确次数、压力轨迹或扫描灰阶校准。StorySeed 使用近似硬度、固定纸纹与侧锋，未模拟真实持笔角度和纸纤维压实。这是一项局部相对明暗检查。

![StorySeed 的 4B 与 4H 交叠练习](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layers.png)

使用 723 × 741 白纸与[两条连续往返路径](examples/graphite-layers.json)。以下灰度中位数范围 0～255，0 为黑。各区在实物中取 24 × 24 像素，在三倍尺寸的模拟图中取对应的 72 × 72 像素。坐标在各自样本内从左上角计。

| 区域 | 扫描图采样中心 | 原文实物 | StorySeed |
|---|---|---:|---:|
| 上方 4B | (126,45) | 123 | 98 |
| 左侧 4H | (46,94) | 196 | 217 |
| 中央交叠 | (120,124) | 40 | 78 |

两者都是交叠处最深、4H 最浅。模拟的 4B 单层偏深、交叠处偏浅。只靠这三个区域无法分离纸张、力度和叠画算法的影响。禁止把这组差值解释成相似度。下一轮应另找笔压、纸张、经过次数可追溯的同一位置扫描序列，重点检查层间相互作用。尚未做专业盲评和豆包实测，第一课保持待验。

### 怎样复核

1. 从上面的论文链接自行保存原 PDF。安装 Pillow 9.1 以上和 PyMuPDF 后运行 `python scripts/compare-graphite.py --paper <PDF路径>`。脚本先核对文件 SHA-256、页内图像编号、位置和尺寸，版本不符时停止。只读本地文件，仓库不收录论文图像。第四轮起，脚本按扫描图的采样尺寸重新计算新旧两版，详见下表。
2. 不带 `--paper` 时只测模拟图和[单笔往返练习](draw-curves.md#往返涂画)。同一笔经过中心 1、2、4、8 次，启用后中位数分别为 196、153、96、53。这是工程回归测试，真实每遍沉积量仍待验证。
3. 在 900 × 313 白纸上重画[开启堆积的 9 笔](examples/graphite-rubbing.json)，比较左列往返笔迹和右侧单程笔迹。

| 关闭堆积 | 打开堆积 |
|---|---|
| ![关闭堆积](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-check.png) | ![打开堆积](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-rubbing.png) |

运行 `cargo build -p storyseed-mcp` 后，用 `python scripts/test-graphite-mcp.py zzbuild/debug/storyseed.exe` 检查本地示例。脚本需要 Python 3.10 以上和 Pillow，逐张验证预演、像素、撤销和重做，带 `-v1` 的图片用原始配方和 `classic` 回放。

### 第四轮纸面叠画

**问题**　同一片纸上先用软笔再用硬笔，交叠处能否压深？在光滑纸上先用硬笔打底，软笔还能挂住多少铅粉？

本轮沿用 [Sousa 与 Buchanan 的论文](https://onlinelibrary.wiley.com/doi/10.1111/1467-8659.00386)，核对[印刷页 42 的图 21](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)。只取上排两张实物扫描，PDF 图像编号分别为 147、150，排除旁边的等值线和下排模拟。两组同时改变了纸张、硬度和顺序，不能用它们直接量化倒序的影响。

**测量**　取 0～255 灰度，越小越黑。模拟图先转灰度，再按 3 × 3 像素取均值缩到对应扫描尺寸。下表每格依次为中位数和标准差，标准差反映局部明暗起伏，也会受笔路和扫描影响。相同像素尺寸不能保证物理分辨率或曝光相同。第三轮直接在大图上取中位数，旧交叠值为 78，本轮统一采样后为 82。新版原尺寸为 40，缩小后为 48。

#### 中纹纸上的 4B 与 4H

| [前版](examples/graphite-layers.json) | [纸面叠画](examples/graphite-medium.json) | [只交换顺序](examples/graphite-reverse.json) |
|---|---|---|
| ![前版](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layers.png) | ![先软后硬](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-medium.png) | ![先硬后软](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-reverse.png) |

三张画均为 723 × 741 白纸，保持第三轮的两条路径、压力 0.28、笔宽与颜色。前两张只差每笔的 `paper:"medium"`。取样沿用第三轮的中心和 24 × 24 窗口。

| 样本 | 4B | 4H | 交叠 |
|---|---:|---:|---:|
| 实物 21(a) | 123 / 61.2 | 196 / 18.1 | 40 / 35.2 |
| 前版 | 101 / 22.8 | 217 / 9.2 | 82 / 14.9 |
| 先软后硬 | 126.5 / 47.1 | 197 / 16.0 | 48 / 29.8 |
| 先硬后软，仅作内部对照 | 126.5 / 47.1 | 197 / 16.0 | 141 / 23.0 |

脚本检查倒序前后两个单层窗口的原始灰度逐像素相同。再把两笔颜色从默认的 `#242426` 换成 [`#08080A`](examples/graphite-deep.json)，[交叠处](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-deep.png)中位数降至 22，单层为 110 和 190，三处都偏深，保留原默认色。

#### 光滑纸上的 8H 与 3B

| [按原路径走一次](examples/graphite-smooth.json) | [仅 3B 沿原路返回](examples/graphite-smooth-return.json) |
|---|---|
| ![单程](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth.png) | ![原路返回](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return.png) |

两张画均为 450 × 468 白纸，`paper:"smooth"`，压力 0.28，每条路径包含多段折返。缩到 150 × 156 后以 (90,37)、(30,57)、(74,77) 为中心，各取 16 × 16 像素。

| 样本 | 8H | 3B | 交叠 |
|---|---:|---:|---:|
| 实物 21(b) | 240 / 4.9 | 93 / 13.1 | 176 / 7.3 |
| 原路径 | 238 / 3.3 | 148 / 20.8 | 191 / 5.8 |
| 3B 原路返回 | 238 / 3.3 | 98 / 22.1 | 172 / 5.0 |

两次都画出了交叠处比 3B 单层更浅的关系。增加回描后单层灰度更接近实物，但颗粒反差进一步偏大。论文没有提供精确笔压与遍数，无法据此认定实物也走了两遍。

#### 换位置复查

参数固定后，在同一张扫描图上另选三个窗口。这里只检查画面内的变化，仍需独立样本验证。

| 样本与窗口 | 实物中位数 | 前版或原路径 | 新版或返回后 |
|---|---|---|---|
| 21(a) 20 × 20，依次 (104,199)、(202,152)、(143,117) | 108、178、47 | 103、222、82 | 131、203、48 |
| 21(b) 12 × 12，依次 (61,111)、(121,102)、(60,72) | 240、88、169 | 235、152、191.5 | 235、103、172.5 |

中纹纸交叠区在两处都改善了。下方 4B 单层偏浅，误差从 5 扩大到 23。下一步先查宽笔侧锋两端的接触量、同一路径反复经过时的纹理变化，保留这些窗口做回归检查。

**第一课待验。** [纸面叠画](draw-curves.md#纸面叠画)用每像素两个字节近似记录松散铅粉和压实程度，按图层分开，工程通过笔迹重建。真实纸纤维、持笔角度与铅粉的横向移动仍未模拟。专业盲评与豆包实测待做。

### 第五轮扁锋与折返

本轮只改扁锋接触。用 `tip:"flat"` 试画时，笔沿运动方向的接触距离在掉头时缩短，横移到下一趟时也收窄。按笔芯软硬和纸面纹理调整落粉。原来的 `point` 和 `side` 保留原效果。最短调用见[扁锋往返铺灰](draw-curves.md#扁锋往返铺灰)。

| 路径 | 侧锋 | 扁锋 |
|---|---|---|
| 中纹纸，4B 后叠 4H | [![原侧锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-medium.png)](examples/graphite-medium.json) | [![扁锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-medium-flat.png)](examples/graphite-medium-flat.json) |
| 光滑纸，8H 后叠 3B，3B 沿原路返回 | [![原侧锋回描](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return.png)](examples/graphite-smooth-return.json) | [![扁锋回描](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return-flat.png)](examples/graphite-smooth-return-flat.json) |

**怎么检查**　仍取第四轮已核验的[图 21(a) 与 21(b) 上排实物扫描](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)。固定两套配方，脚本校验只改了 `tip`。模拟图按 3 × 3 区块取均值，按运笔轴线每 10 像素取一个条带，覆盖两端内侧、中段和交叠边界。最外缘的不规则毛边不计入。4B、4H、8H、3B 各取 17、17、9、11 段，带宽分别为 32、28、18、20 像素。轴线交叠处会分别计入两条笔迹，54 段来自两张图，不能当作 54 个独立样本。

每段分别计算灰度中位数与标准差。下表给出各段相对实物的绝对差的平均值，越小越接近。标准差会同时受纸纹、交叠边界和笔路位置影响。用 `python scripts/compare-graphite.py --paper <PDF路径>` 可查看各段的中位数和汇总差异。

| 笔芯 | 中位数平均绝对差，侧锋 → 扁锋 | 标准差平均绝对差，侧锋 → 扁锋 |
|---|---:|---:|
| 4B | 18.09 → 15.85 | 9.65 → 8.77 |
| 4H | 18.44 → 18.18 | 6.18 → 6.26 |
| 8H | 8.89 → 9.00 | 3.98 → 4.78 |
| 3B | 8.55 → 6.41 | 5.03 → 3.79 |

**改善与退步**

- 4B 首尾两段的灰度中位数由 150、149 降至 127、130，实物为 116、121。第四轮抽查的下方窗口 (104,199) 从 131 降到 118，实物为 108。上方窗口 (126,45) 从 126.5 降到 114，反而偏深，实物为 123。
- 光滑纸 3B 单层窗口 (30,57) 的灰度标准差由 22.1 降到 12.2，实物为 13.1。交叠处的标准差从 5.0 降到 2.5，实物为 7.3，层次损失明显。
- 8H 的两项误差都增大了。4H 的交界处也有明显位置偏差，例如第 4 段的灰度中位数为 112，实物为 176。手工近似的笔路与扫描图未严格配准，不能将差异全部归因于笔型。

**过程记录**　最早的扁锋在短距离横移处留下矩形浅斑，原路返回还会在两端留下圆头。改用沿笔路的短接触面，单独处理横移和直接反向。测试覆盖直角、回折、横移分段、工程回放和超采样。此处为二维近似，尚未测量真实笔尖的接触形状。

**第一课待验。** 保留原侧锋。下一步应把单层、交叠内部和交界处分别统计，优先检查硬笔压痕与软笔叠画时的纹理损失。两份扫描的精确运笔次数、笔压和路径未知，尚需独立样本、专业盲评与小模型实测。

### 第六轮低推理档实测与硬笔压痕

#### Cursor 实测

Cursor CLI 2026.12.23-045d656 列出了 Nano，但服务端拒绝该请求，团队剩余额度仅适用 Grok。选用可用的 Grok 4.5 Low，参数为 `--mode ask --model cursor-grok-4.5-low`。低推理档不代表模型参数规模或能力排名。未改动团队设置。

在空目录中分别给出简短的中文参数说明与题目，无坐标范例。共三道首答、两次附反馈重试，五次均由独立会话返回 JSON。测试程序将原始回答交给工作区构建的 MCP 渲染，640 × 640 白底，画布 ID 与题目一致。模型没有看到成图，也没有自行调用 MCP。反馈由测试者根据渲染和坐标检查写成文字，未代改模型的点位。

| 题目 | 验证结果 |
|---|---|
| [两笔十字](examples/graphite-cursor-cross.json) | 先用 8H 竖画，再用 3B 横向原路返回，笔序、位置、长度、压力、纸面和笔型均符合题意 |
| [四条试笔](examples/graphite-cursor-ladder.json) | 4H、HB、2B、6B 等距水平排列。各行中央一半宽度的灰度中位数为 231、204、197、191 |
| [五根草](examples/graphite-cursor-grass.json) | 首答的五个尖端都朝右，但笔迹挤在一起。第一次反馈后有一根朝左。第二次反馈后五个尖端均在根部右上方 |

| [首答](examples/graphite-cursor-grass.json) | [反馈一次](examples/graphite-cursor-revised.json) | [反馈两次](examples/graphite-cursor-final.json) |
|---|---|---|
| ![挤在一起](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-cursor-grass.png) | ![左侧一根偏向左](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-cursor-revised.png) | ![五尖向右](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-cursor-final.png) |

用灰度小于 245 的像素衡量分离度，合并一个像素的空隙。在 y=345、390 两行，三版分别数出 3/3、5/5、6/5 段。末版 y=345 的第 4 根在 x=453、454 断开，脚本多计一段。单行像素段不能直接当作笔画数。首答表明模型能遵循格式，尚缺少对成图疏密的判断。这里只有三道题，不能推断所有场景的首次成功率。

完整[题目、模型回执中的耗时与原始回答索引](graphite-cursor.json)可供复核。`python scripts/check-graphite-cursor.py` 检查本地参数和测量结果。上文的 `test-graphite-mcp.py` 可逐张重新渲染，两个脚本均不调用外部模型。

#### 压痕与纹理

只在第一笔 8H 底稿上开启 [`imprint`](draw-curves.md#硬笔压痕)，沿用第五轮 3B 回描。把硬铅留下的颜色与纸面压实程度分开估算，改变后续软铅在同一位置的附着量。仍用[论文图 21(b) 上排实物扫描](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)和第四轮窗口。每格依次为灰度中位数与标准差。

| 位置 | 实物 | [原扁锋](examples/graphite-smooth-return-flat.json) | [开启压痕](examples/graphite-smooth-imprint.json) |
|---|---:|---:|---:|
| 8H 单层 | 240 / 4.9 | 238 / 3.3 | 239 / 4.0 |
| 3B 单层 | 93 / 13.1 | 88 / 12.2 | 88 / 12.2 |
| 交叠内部 | 176 / 7.3 | 172 / 2.5 | 174 / 6.1 |

| 原扁锋 | 开启压痕 |
|---|---|
| ![原扁锋](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-return-flat.png) | ![硬笔压痕](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-smooth-imprint.png) |

第一稿交叠区标准差达到 7.9，但 12 × 12 窗口内水平和垂直邻近像素的灰度绝对差均值为 7.26，实物仅 3.16。扩大纸面纹理尺度后该值为 3.30。第二个交叠窗口为 4.37，实物为 4.12。8H 单层为 2.31，仍高于实物的 1.38。沿 3B 的 11 段中位数平均绝对差从 6.41 增至 7.64，8H 从 9.00 降至 8.00。保留可选开关。

另将模型的十字练习复制为[压痕对照](examples/graphite-cross-imprint.json)，仅增加一次开关。交叠区标准差从 7.4 增至 9.1，3B 单层窗口逐像素不变。这张图仅用于检查换路径后的响应，没有对应实物。压痕使用经验模型，尚未模拟铅粉的横向迁移。

**第一课待验。** 下一步先检验同一支硬笔在不同压力下的留痕，再复查交界处的退步。保留独立实物样本、专业盲评和模型自主调用 MCP 三项待办。

### 第七轮石墨线的间距与压痕

#### 从同一份原稿比较两种反馈

沿用[上一轮五根草的首答](examples/graphite-cursor-grass.json)。这次固定根部和每笔的笔宽。Grok 4.5 Low 通过 Cursor CLI 接受原题、上一稿和本地 MCP 的 `check` 返回值，每次在空目录新开会话输出完整 JSON。模型没看到渲染图，脚本负责调用本地 MCP。下图使用模型返回的坐标，没有手工挪点。

| 初稿 | 仅提示问题，连续修改三次 | 从初稿重来，附坐标建议一次 |
|---|---|---|
| ![五笔挤成三组](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-cursor-grass.png) | ![仍有两笔靠得太近](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feedback-3.png) | ![五笔展开](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-guided-1.png) |

| 试画 | 中段拥挤的笔序 | 两行墨迹组数，y 为 345、390 | 83 行中恰有五组的行数 |
|---|---|---|---:|
| 原稿 | 1 和 2、1 和 5、2 和 5 | 3、3 | 0 |
| [仅提示一](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feedback-1.png) | 2 和 3、3 和 5 | 3、3 | 0 |
| [仅提示二](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feedback-2.png) | 2 和 4 | 4、4 | 5 |
| [仅提示三](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feedback-3.png) | 1 和 4 | 5、4 | 9 |
| [附建议](examples/graphite-guided-1.json) | 无 | 5、5 | 49 |

原稿最短一笔从 y=74 到 48。取这段垂直跨度的中间一半，在 640 × 640 图上固定检查第 349 到 431 行。每行统计灰度低于 245 的连续段，间隔一个像素时合并。附建议一稿还有 30 行不足五组，4 行超过五组。纸纹、提笔和线条靠近都能影响计数，单行组数只供复核。左边第一根偏直，整体节奏还有改善空间。

两种反馈各做了一条修改链。结果只能说明这道题上的差异。附建议时，**引擎计算第 1、2 笔的新坐标**，模型准确替换这两串点，其他三笔及所有笔刷设置保持不变。脚本会核对每轮提示词里的原稿、反馈和下一稿。可查看[三次提示记录](graphite-feedback.json)、[附建议的记录](graphite-guided.json)和[工具用法](draw-curves.md#落笔前检查间距和方向)。

#### 怎样判断两笔挤在一起

把展开后的每条曲线按弧长分成 16 段。在中间一半取 9 个点，检查它们到另一条折线中间 75% 的最短距离。如果连续 5 点都小于两笔标称半径之和的 1.4 倍，记录这一对。长短不等时双向检查。共用起点和短暂交叉通常不会触发提醒。阈值是工程选择，不能据此判断笔触是否漂亮。

启用 `suggest` 后，先试拥挤关系最多的笔。以起点为轴，在画布像素坐标中左右试转，每次多 2 度，最多 36 度。候选点换回输入单位并保留两位小数，重新生成曲线，额外留出半个候选笔宽的半径余量。只返回能消除全部已检拥挤、满足方向并保持控制点在画布内的一组替换点。搜索范围有限，找不到时只报告问题。

在 640 × 640、800 × 400 和 400 × 800 三种画幅，四个斜向，3、5、7 笔及 0.6、1、2 三种笔宽下组合测试。108 组刻意挤在一起的合成笔迹里，92 组给出建议且重新预演通过，16 组没有建议。按笔数分别为 36/36、32/36、24/36。这是几何回归测试，没有调用 108 次模型，也不表示画质达标。

#### 同一纸面上的九档压力

使用[上轮十字练习](examples/graphite-cross-imprint.json)，在相同纸面坐标上改变 8H 压力。每次用 3B 以 0.28 压力沿相同路径往返，分别测量叠画前后中心 40 × 40 像素的平均灰度。下表列出九档中的四档。新增黑度等于叠画前灰度减去叠画后灰度。

| 8H 压力 | 8H 灰度 | 交叠灰度 | 3B 新增黑度 |
|---:|---:|---:|---:|
| 0 | 255.00 | 158.19 | 96.81 |
| 0.14 | 250.72 | 181.50 | 69.22 |
| 0.28 | 248.84 | 187.46 | 61.38 |
| 1 | 242.98 | 197.55 | 45.43 |

九档中 8H 自身逐步加深，后续 3B 贡献逐步下降。压力为零时中心窗口与只画 3B 一致。这个对照验证了模拟响应和撤销恢复。缺同压力、同纸、同运笔次数的实物数据，无法标定压痕强弱。

在仓库根目录运行下列命令即可离线复查已保存的模型输出、几何建议、压力实验和示例图。按本机实际构建路径替换可执行文件。

```powershell
python scripts/check-graphite-cursor.py --binary zzbuild/debug/storyseed.exe
python scripts/check-graphite-pressure.py zzbuild/debug/storyseed.exe
python scripts/test-graphite-mcp.py zzbuild/debug/storyseed.exe
```

**第一课待验。** 下一步复查合成测试中无解的宽笔迹，以及几何上已分开、落到纸上仍难分辨的区域。实物压痕标定和专业盲评仍待进行。

### 第八轮石墨线的轻重与转折

![竹子运笔练习](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-bamboo.png)

[竹子习作](examples/graphite-bamboo.json)在 1000 × 1120 白纸上共画了 128 笔石墨。84 笔用 [`gesture`](draw-curves.md#转弯时加重)，14 笔用 `flick`，另有 30 笔直接给定压力。观察叶根能否接上细枝、叶身能否渐次展开，以及叶尖能否提起。构图和笔迹由本轮编排，本地 MCP 渲染。叶片仍有成组重复的感觉，几处枝叶重合时前后关系不够清楚。

#### 同位置比较转折

新画法只给原曲线分配压力。沿弧长轻起，在约 38% 处按实，再渐渐提笔。比较落点前后的走向，在弯折附近加重，平滑处理邻近点以免留下单个黑斑。该曲线是绘画设计选择，尚无匹配的手写压力记录作标定。

![上半为对称收笔，下半为转折加重](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-gesture-sheet.png)

[试笔纸](examples/graphite-gesture-sheet.json)的上下两组便于直接看，但落在不同纸纹上。定量实验另外在同一张纸的同一位置反复画、测量、撤销。用 2B 中纹纸，笔宽为短边的 1.2%，让笔从左向右走到正中，再分别直行、上折或下折。检查中心方窗，边长为画幅的 1/16。黑度取窗内每像素 255 减灰度的总和。

下表是 640 × 640 下 `gesture` 的局部黑度除以同路径 `taper` 的局部黑度。小于 1 表示变浅。

| 颗粒强度 | 直行 | 上折 | 下折 |
|---:|---:|---:|---:|
| 0 | 0.851 | 1.053 | 1.053 |
| 0.75 | 0.864 | 1.049 | 1.052 |

320、640 和 960 三种边长与两档颗粒强度共六组，直行均变浅，转折均加深。这个实验验证笔触控制，无法据此推断作品水平。核对过的论文图 20 的实物试色没有连续运笔压力数据。

#### 保留两次试画

沿用上轮 Grok 返回的五笔坐标。只把 `touch` 从 `taper` 换成 `gesture`，同样检查 349 到 431 行。两张试验稿保留当时的 PNG，当前配方重画得到定稿。此次没有重新调用外部模型。

| 画稿 | 恰有五组的行数 | 整张图黑度总和 | 观察 |
|---|---:|---:|---|
| [上轮对称收笔](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-guided-1.png) | 49 | 466070 | 对照 |
| [试验一](studies/graphite-gesture/gesture-first.png) | 47 | 349838 | 到四分之一处就按实，根部容易挤在一起 |
| [试验二](studies/graphite-gesture/gesture-second.png) | 55 | 279466 | 降低压力并延缓起笔，分组增加，整体过淡 |
| [本轮定稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-gesture.png) | 48 | 388755 | 保留转折和长收笔，分组没有超过对照 |

不把单一行数用作选稿标准。试验二整体黑度下降约四成，太轻的笔迹也会使相邻的线分开。定稿仍较轻，适合强调方向和转折。需要对称形状时继续用原画法。

#### 宽笔迹复查

沿用第七轮 108 组合成测试。对明确要求共同起点且指定方向的笔迹，按小角度优先的次序把试转上限由 36 度扩大到 72 度。其他情况仍限 36 度。起点、笔宽、方向要求和间距阈值不变。

给出建议且重新预演通过的组数从 92 增至 104。剩余 4 组均为 400 × 800 画布上宽度 2%、共 7 笔的四个斜向。预检只说明几何条件，较大的旋转还需检查构图是否合意。

在仓库根目录运行 `python scripts/check-graphite-gesture.py zzbuild/debug/storyseed.exe` 复查四张草稿、试笔纸配方和转折测量。用上一节的 `check-graphite-cursor.py --binary` 命令复查宽笔迹。两张试验稿只读图统计，不计入 MCP 重画测试。

**第一课待验。** 接下来继续对照细线在不同纸面上断续落粉的情况，重点分清刻意提笔和纸纹造成的意外断线。

### 第九轮细线与纸纹

#### 同一幅蒲公英，换一支笔尖

| [普通笔尖的笔迹](examples/graphite-dandelion-point.json) | [细笔尖的笔迹](examples/graphite-dandelion.json) |
|---|---|
| ![普通笔尖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion-point.png) | ![细笔尖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion.png) |

两稿各用 120 条输入展开为 226 笔，只改 `tip`。放大看右侧飘起的种子，细柄的连续性更好。整幅图的黑度总和从 5,256,112 变为 5,208,061。代价是部分干涩的断纹也减弱了，花球的放射排列仍显规则。保留原有 `point`，需要连贯细线时可选 [`fine`](draw-curves.md#细笔尖)。

细笔尖按接触宽度减弱大块纸纹和笔锋边缘对落粉的影响，保留细小颗粒。它沿用原路径、笔宽与压力，不在画完后连线。关闭颗粒后，两种笔尖在下面 18 组试笔纸上逐像素相同。

#### 怎样判断细线断续

白底方纸边长 320、640、960 像素，分别试中纹纸和光滑纸上的横线、竖线和斜线。每页 27 笔，组合 HB、2B、4B，短边的 0.15%、0.25%、0.40% 三种宽度及 0.09、0.25、0.65 三档压力。

避开两端，沿笔迹逐个截面取最深像素，黑度为 255 减灰度。只统计无颗粒对照中黑度至少为 16 的位置。打开颗粒后，若整个截面黑度都低于 11，计为一个近白位置。相邻多个位置可能属于同一处断线。阈值用于内部回归，未用实物标定。

| 范围 | 有效位置 | 普通笔尖近白位置 | 细笔尖近白位置 | 细笔尖相对整页黑度 |
|---|---:|---:|---:|---:|
| 640 中纹纸横线 | 11,000 | 1,003 | 7 | 97.5% |
| 320 光滑纸斜线 | 4,475 | 120 | 29 | 99.8% |
| 全部 18 组，颗粒 0.75 | 209,900 | 10,860 | 392 | 99.0% |

18 组的近白位置均减少。小画幅斜线仍有残留。总黑度按整页求和，可用于检查是否靠整体加深获得改善。

#### 直接降低颗粒强度会怎样

在 640 中纹纸横线上，比较沿线间隔 1 和 10 像素的截面黑度平均绝对差。前者反映细纹，后者也受较大尺度明暗变化影响。

| 笔尖 | 颗粒 | 近白位置 | 间隔 1 像素 | 间隔 10 像素 |
|---|---:|---:|---:|---:|
| 普通 | 0.75 | 1,003 | 16.82 | 33.79 |
| 普通 | 0.30 | 58 | 7.36 | 14.58 |
| 细 | 0.75 | 7 | 8.20 | 14.49 |

与直接调低颗粒相比，这组细笔尖在 10 像素间隔上的变化接近，保留了更多相邻像素变化。回看五根草的[原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-gesture.png)和[细笔尖稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-gesture-fine.png)，83 行中恰好分出五组的行数只从 48 增至 49。线条变连贯，对笔迹挤在一起的问题帮助有限。

在仓库根目录运行 `python scripts/check-graphite-fine.py zzbuild/debug/storyseed.exe` 可核对配方、统计示例并重画全部试笔纸。追加 `--quick` 可只重画 640 中纹纸横线。

**第一课待验。** 这批试笔检验数字笔迹的连续性。下一步继续研究运笔差异，重点检查同一组短线的起笔、转折和收笔是否过于整齐。仍需可核验的同条件实物细线样本和画师盲评。

### 第十轮固定关键点的运笔变化

![叶片石墨习作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-leaf-study.png)

[叶片笔迹](examples/graphite-leaf-study.json)用 1050 × 810 白纸，共 128 笔。先按叶脉分区往返铺灰，再用细笔尖补出暗线。第一版叶脉淹没在阴影中，第二版留白过宽，第三版局部亮斑过强。第四版缩窄留白并加重主脉一侧，叶片下半部依然有规律条纹。形状、分区和用笔由本次习作安排，不能据此推断模型已经能独立画出这样的叶片。

**参考范围**　核对了大都会艺术博物馆[威廉·特罗斯特·理查兹《Leaves》](https://www.metmuseum.org/art/collection/search/11898)（1855，馆藏号 65.275.1，石墨、米白色纸（wove paper），7.6 × 10.2 厘米）及[馆方图像](https://images.metmuseum.org/CRDImages/ad/web-large/ap65.275.1.jpg)。观察叶脉如何在亮线、暗线和周围灰面之间切换。馆方未给出每笔压力、顺序或铅笔硬度，仅用作视觉参考。这张单叶为新构图，没有把馆藏图像作为画布输入。

#### 同一路径能改变多少

| [原蒲公英](examples/graphite-dandelion.json) | [加入手绘变化](examples/graphite-dandelion-hand.json) |
|---|---|
| ![原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion.png) | ![手绘变化稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-dandelion-hand.png) |

沿用 120 条输入、226 笔。只增加 [`hand`](draw-curves.md#手绘变化)，宽度低于 4 像素用 0.85，其余用 0.31。右侧种子的细柄和冠毛弯度有变化，花球仍有放射状重复感。固定关键点能保住连接关系，也限制了改变整体排列的能力。

![左右两列对照试笔](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-hand-sheet.png)

为避免左右两边的纸纹差异干扰比较，测量时将[左侧的 12 笔](examples/graphite-hand-sheet.json)反复画在同一位置。每笔长 380 像素，直径 6 像素。用每像素的黑度（255 减灰度）作为权重，在中间 40 像素内测横线的上下偏移，在整条线上测黑度重心离左端的距离。下表是 12 笔之间的总体标准差，单位为像素。

| 纸面 | hand | 种子 | 中段上下偏移的标准差 | 黑度重心横坐标的标准差 |
|---|---:|---|---:|---:|
| 中纹 | 0 | 17 | 0.05 | 1.74 |
| 中纹 | 0.9 | 17、23、41 各测一次 | 2.69～3.36 | 4.47～5.71 |
| 光滑 | 0 | 17 | 0.03 | 0.91 |
| 光滑 | 0.9 | 17、23、41 各测一次 | 2.68～3.36 | 4.20～5.51 |

六组平均每笔黑度总和相对各自对照的变化均小于 2%。每组固定种子重画，图像一致。这些数据说明弯度和轻重分布有变化，数值越大并不代表越像手绘。运行 `python scripts/check-graphite-hand.py zzbuild/debug/storyseed.exe` 可复查。

**第一课待验。** 下一步用同一条长弧线比较稀疏与密集关键点，检查运笔变化在接点附近是否显得刻板。仍缺实物运笔压力记录与专业盲评。

### 第十一轮长线与转折

![兰草石墨习作](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-orchid.png)

[兰草笔迹](examples/graphite-orchid.json)共 126 笔，1100 × 900 白纸。第一稿中，主茎经过普通引导点时产生偏移，分枝起点却固定，交接处出现了缺口。第二稿在主茎上补足连接点并用 `hand` 固定，长叶保留 [`flow`](draw-curves.md#连贯运笔)。第三稿把右侧花朵略微上移，避免花瓣尖刚好贴着叶缘。花瓣仍像同一片旋转出来的，根部和几条粗叶上的石墨分布也偏硬。

#### 加密引导点会怎样

![两种模式各画五条线](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-flow-sheet.png)

[试笔图](examples/graphite-flow-sheet.json)左列为 `hand`，右列为 `flow`，各行给同一条弧线 5、9、17、33、65 个点。左列在相邻关键点之间变化，点很密时变化空间随之缩小。右列按走过的距离控制弯度和轻重，只在指定转角分段。普通引导点不再保证精确经过。显式压力不另作调整。

#### 同位置复测

试笔图保留纸纹，定量复测另用 800 × 600 白纸，笔宽 6 像素，4B 细笔尖，关闭颗粒。直线和弧线都用 17、23、41 三个固定种子分别测量，`hand` 或 `flow` 强度为 0.9。每个点数都另画一条关闭运笔变化的对照线。

沿横轴 x = 90～709 逐列用黑度加权求笔迹中心。每条线先减去相同点数的对照，得到运笔带来的纵向偏移。再与 65 点版的偏移作差，求均方根，最后对三个种子取平均。表内单位为像素，越小表示加点对运笔变化的影响越小。

| 路径与模式 | 5 点对 65 点 | 9 点对 65 点 | 17 点对 65 点 | 33 点对 65 点 |
|---|---:|---:|---:|---:|
| 直线 hand | 2.694 | 1.459 | 0.699 | 0.367 |
| 直线 flow | 0.001 | 0.001 | 0.001 | 0.001 |
| 弧线 hand | 2.719 | 1.485 | 0.714 | 0.376 |
| 弧线 flow | 0.015 | 0.007 | 0.004 | 0.002 |

例如种子 17 的弧线，`flow` 相对自身对照的偏移幅度从 5 点的 2.691 像素到 65 点的 2.692 像素，变化得以保留。另将每列总黑度除以同点数对照的总黑度，比较 5 点和 65 点的比值。三组弧线的比值差均方根在 `flow` 下为 0.0081～0.0120，在 `hand` 下为 0.0867～0.1754。黑度受到线宽、落粉和栅格采样影响，不能当作实物压力。

这些测试只衡量两条指定路径在加点时的稳定性。底稿插值本身会随点数改变，表中结果不能当作成图位置误差。运行 `python scripts/check-graphite-flow.py zzbuild/debug/storyseed.exe` 可复测。在仓库根目录运行 `python scripts/test-graphite-mcp.py zzbuild/debug/storyseed.exe` 可逐张检查示例。

#### 变化过强会压缩间距

复用[五根草](examples/graphite-gesture-fine.json)的坐标、原画幅、纸面和自动压力，只改 `flow`，不指定种子。检查第 349～431 行（从零计数），沿用第七轮的分组算法。

| flow | 正好分成五组的行数（共 83 行） | 间距检查 |
|---|---:|---|
| 0 | 49 | 通过 |
| 0.25 | 56 | 通过 |
| 0.55 | 53 | 通过 |
| 0.9 | 41 | 报告拥挤 |

相近的长线可以先从 0.25 试起，用 `preview_only:true` 配合 `check:{"separate":true}`。0.25 仅在本组四档中分组数最高，换路径或种子需重看。复测命令加 `--grass-only` 可单独检查这组。此次复用原始坐标，未重新调用外部模型。

**第一课待验。** 下一步继续用长弧线检查宽笔迹里的规律斑纹。固定路径和压力，分开比较笔宽、纸纹与笔尖方向的影响。实物标定和专业盲评仍待完成。

### 第十二轮粗笔迹的纸纹

| 中纹纸 `medium` | 素描纸 `sketch` |
|---|---|
| ![原兰草](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-orchid.png) | ![换纸后](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-orchid-sketch.png) |

[原稿](examples/graphite-orchid.json)和[新稿](examples/graphite-orchid-sketch.json)都用 126 笔，仅改 `paper`。沿宽叶看，原来成排的深浅块减弱，细砂感还在。白底全图累加 255 减灰度，新稿比原稿高约 0.13%。叶片的体积感、花瓣的重复感仍需另验。

**定位。** 在 6B 细笔尖宽线中，扣除各自无颗粒底稿后，正反向残差的相关系数为 0.989。反向仍保留相同的斑点，提示需要检查纸面。中纹纸的纤维层按固定间距插值。将颗粒强度减半，斑点变浅，纹理仍与原网格对齐。素描纸改变纤维方向和间距，使用缓慢变化的局部偏移打散格点，同时保留原来的压实和叠画参数。纸纹坐标固定，旧画稿的默认选项不变。

**试笔。** [四种笔尖对照图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-sketch-sheet.png)和[参数](examples/graphite-sketch-sheet.json)展示变压力弧线，左中纹纸、右素描纸。下表另用 640 × 640 白底固定条件测量，6B、压力 0.6、颗粒 0.5、笔宽 16、28、44 像素，各画水平线和斜线。每行汇总六组，左值为中纹纸，右值为素描纸。

| 笔尖 | 大块明暗起伏 | 相邻像素灰度差 | 与原纸纹网格的关联 |
|---|---:|---:|---:|
| fine | 26.01 → 11.49 | 17.05 → 18.95 | 0.2209 → 0.0068 |
| point | 34.21 → 16.71 | 28.10 → 30.10 | 0.1293 → 0.0046 |
| side | 30.45 → 14.96 | 24.99 → 26.49 | 0.1225 → 0.0060 |
| flat | 31.88 → 15.76 | 26.16 → 27.92 | 0.1241 → 0.0061 |

取无颗粒底稿黑度高于峰值 78% 的内部，扣除底稿后，计算 5 × 5 滑动均值的标准差和水平方向相邻像素差的绝对值均值。网格指标按整张试笔图计算，将横纵相邻差的平方分别除以均值、减一，再投影到中纹纸原纤维网格的两个基频，取振幅均值。24 组的大块起伏均下降。该指标只检查已知网格，其他频率仍可能出现规律。细笔尖改用光滑纸或把中纹纸颗粒降至 0.25，相邻差分别降到 11.91 和 9.86，细纹也会一起变弱。

**实物复查。** 复用已核验的[论文图 21(a) 上排实物扫描](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)。[中纹纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-medium-flat.png)和[素描纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-sketch-flat.png)均为扁锋先 4B 后 4H、压力 0.28。将渲染图以 BOX 缩小至扫描尺寸，每条笔迹各取 17 个区域。下表为区域灰度中位数与标准差各自相对扫描的平均绝对误差，越小越接近扫描。

| 设置 | 4B 明暗误差 | 4H 明暗误差 | 4B 反差误差 | 4H 反差误差 |
|---|---:|---:|---:|---:|
| 中纹纸，默认颗粒 | 15.85 | 18.18 | 8.77 | 6.26 |
| 素描纸，默认颗粒 | 12.79 | 15.97 | 23.45 | 14.22 |
| 素描纸，颗粒 1 | 16.09 | 19.06 | 17.02 | 9.52 |

缩小后，素描纸的明暗更接近这张扫描，但反差损失明显。提高颗粒强度仅能补回一部分，明暗误差又增大。34 个区域来自同一张扫描，实物压力、往返次数未知。保留中纹纸供粗纹叠画使用，暂不据此标定纸面。

复测需要 NumPy、Pillow。加 `--paper` 时需要 PyMuPDF 和前面核验过的本地论文。省略该选项可单独测笔迹和检查两对画稿参数。

```powershell
python scripts/check-graphite-sketch.py zzbuild/debug/storyseed.exe --paper zzbuild/graphite-sousa.pdf
```

本轮 150 个自动化测试通过，本地 MCP 对 44 张石墨示例逐像素复现并验证撤销重做。[素描纸教程](draw-curves.md#素描纸)中的调用已单独执行。未重新调用外部模型。旧 JSON 兼容，直接构造 Rust 的 `DrawCommand::Graphite` 时需补充 `sketch: false` 以保留原有行为。

**第一课待验。** 下一轮固定笔迹，逐级缩小，检查能否保留不规则的中等尺度纹理，兼顾原图和小图的反差。仍需独立实物样本、压力标定和专业盲评。

### 第十三轮多分辨率石墨画

用[同一份 126 笔《兰草》](examples/graphite-orchid-sketch.json)验证大画布。将 1100 × 900 原稿的坐标和笔宽等比换算并居中，在三张横向白纸上分别落笔。采用免费档本地 MCP，`export` 指定 1 倍。每个版本每档测三次，记录本机 release 版 `draw_curves` 往返耗时的中位数，排除建画布、撤销、重做和图片编码。旧版使用明确宽高，新版两次用预设、一次用明确宽高。

| 原生画布 | 改前 | 改后 | 全图平均黑度（0～255） | PNG 字节 |
|---|---:|---:|---:|---:|
| 2560 × 1440 | 0.581 秒 | 0.151 秒 | 6.9550 | 765457 |
| 3840 × 2160 | 1.541 秒 | 0.319 秒 | 6.9574 | 1456235 |
| 7680 × 4320 | 7.464 秒 | 1.330 秒 | 6.9600 | 4421940 |

石墨绘制只清理每条水平带中笔尖可能触及的列，保留纸面绝对位置和往返顺序。三档分别与优化前的对应 PNG 核对，文件内容一致。耗时受本机负载和画稿留白影响，8K 旧版范围为 4.966～7.688 秒，新版为 1.236～1.935 秒。

**缩图复查。** 三档原图均按 BOX 缩至 640 × 360。与 2K 缩图相比，4K 和 8K 缩图的平均绝对灰度差分别为 0.0212 和 0.0368。引擎逐行合成的预览与对应 BOX 缩图各像素相差不超过 1 级。8K 原图返回 640 长边预览只需 78847 字节 PNG。另测竖版 4320 × 7680 的透明底单笔和 540 × 960 预览。

**边界。** 自定义宽高和预设沿用同一套采样上限。预览只影响返回图。超采样重画时跳过临时撤销历史，单图层中间分辨率限制为 268435456 像素。单独执行了核心库 4K ×4、8K ×2 石墨单笔测试，解码检查尺寸、右下方笔迹和透明背景。这项验证未使用商业许可证，也不代表多图层的内存上限。

复测使用 Pillow，命令中的输出目录用于存放原图和预览。用旧版二进制时追加 `--baseline`，另选输出目录。

```powershell
cargo build --release -p storyseed-mcp
python scripts/check-graphite-resolution.py zzbuild/release/storyseed.exe --output output/graphite-resolution13
cargo test --release -p storyseed-core --test graphite graphite_large_png_supersampling -- --ignored --exact
```

[使用预设与预览](draw-curves.md#多分辨率绘制) · [复测脚本](../scripts/check-graphite-resolution.py)

**第一课待验。** 大量留白会降低整图平均差异。本轮检查的是同一组笔迹在不同尺寸下的稳定性，前一轮实物扫描中发现的中等尺度纹理损失仍需单独验证。

### 第十四轮连续落笔与历史记录

**架构判断**　保留以绘画指令为准、像素与纸面沉积可重建的设计。分别测量整幅画一次提交和模型边看边画时的多次小修改。上轮《兰草》只提交一次，无法反映逐笔修改的成本。

| 路径 | 检查发现 | 本轮处理 |
|---|---|---|
| 纯石墨追加 | 每组都会复制图层、沉积和已有指令。8K 单层 RGBA 和一张沉积表分别为 126.56 和 63.28 MiB | 一次校验整组路径、颜色、参数和目标图层，通过后按原顺序原地绘制。无纸面参数的笔迹仍会结束之前的沉积 |
| 历史记录 | 每步保留相同的旧指令前缀，连续撤销还会重画每个中间版本 | 石墨追加只记录原长度，撤销时把移出的指令交给重做栈。局部改画等操作保留场景快照。一次多步请求只重画终点 |
| 预览和导出 | 不透明白纸和全透明留白也逐像素计算混色 | 两条路径共用合成逻辑，全覆盖时直接复制，全透明时跳过。半透明仍走原混色公式 |

本机 release 版通过 stdio MCP 调用。白底单图层先画一笔初始化纸面，再按像素坐标逐次追加 9 像素宽、约 80 × 125 像素范围的 4B 细线。2K 追加 160 笔，4K 和 8K 各追加 24 笔。每次只提交一笔，不随笔返回图片。预览长边设为 640，撤销和重做各用一次五步请求。每个版本新开进程跑三轮，表内为改前 → 改后的毫秒中位数，追加先取每轮的单笔中位数。

| 画布 | 追加一笔 | 预览 | 撤销五步 | 重做五步 | 保存工程 |
|---|---:|---:|---:|---:|---:|
| 2K | 5.63 → 0.51 | 154.5 → 14.8 | 280.8 → 62.0 | 292.7 → 61.0 | 15.1 → 20.8 |
| 4K | 11.51 → 0.87 | 338.8 → 40.2 | 110.1 → 32.4 | 181.6 → 40.5 | 20.4 → 20.3 |
| 8K | 48.72 → 0.53 | 1439.8 → 86.7 | 381.7 → 61.6 | 400.8 → 73.1 | 47.1 → 47.7 |

2K 连画 160 笔期间进程常驻内存净增量中位数由 16.36 降至 0.31 MiB。此数受分配器影响，不含初次建纸，也不表示峰值。2K 的保存耗时上升，本轮未改保存格式。各档笔迹覆盖范围固定，结果只用于同尺寸前后比较，不能推算画满整页的时间。

**正确性**　[连续落笔复测脚本](../scripts/check-graphite-edits.py)比较两版原图与预览的 SHA-256，并检查撤销、重做、保存和重开。三档都一致。另用[多分辨率脚本](../scripts/check-graphite-resolution.py)重画 126 笔《兰草》，三张原图和三张预览与第十三轮文件逐字节相同。44 张石墨示例通过像素复现和撤销重做。回归用例覆盖无效末笔、跨图层和局部修改、100 步上限、撤销后分支，以及全部 256 档源透明度。

复测需要 Pillow 和 psutil。先保留改动前的本地构建供对比。省略 `--compare` 可单独测当前版。

```powershell
cargo build --release -p storyseed-mcp
python scripts/check-graphite-edits.py zzbuild/release/storyseed.exe --compare zzbuild/graphite-before14.exe
```

**后续风险**　混合笔刷组仍会复制全画布，长历史撤销仍需从头重放目标版本。旧工程打开时先解压图层再按指令重建，下一次检查应独立计时并保留损坏文件检查。继续第一课时固定上述基线，同时用实物扫描复查缩小后的纸纹反差。此次加速保持原有笔迹，画质仍待验收。

### 第十五轮缩图后的石墨颗粒

沿用[论文图 21(a) 上排扫描](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)和第十二轮固定配方。脚本核验本地 PDF 的文件摘要、图像位置、尺寸与通道。白纸上先画 4B 再叠 4H，使用扁锋、压力 0.28。仅替换纸张，模拟图由 723 × 741 按 BOX 缩至 241 × 247。实物压力、往返次数未知，两条笔迹来自同一张已用于调试的扫描，不能据此推算还原率。

| 固定区域灰度标准差 | 实物 | 素描纸 | 粗纹纸 |
|---|---:|---:|---:|
| 4B | 61.18 | 29.45 | 55.54 |
| 4H | 18.05 | 10.72 | 15.08 |
| 交叠 | 35.23 | 17.58 | 36.04 |

素描纸颗粒强度调到 1 时，4B 区域标准差只到 35.3。粗纹纸在纸面坐标上叠加方向不同的纤维簇。初稿的宽带偏规则，第二版改变局部方向，第三版缩短簇间距。按画布短边换算到 640 像素后，名义笔宽从 3 到 7 像素逐渐引入粗纹，更细的线沿用素描纸。

| 每条笔迹 17 段的平均绝对误差 | 素描纸 | 粗纹纸 |
|---|---:|---:|
| 4B 灰度标准差 | 23.45 | 7.05 |
| 4H 灰度标准差 | 14.22 | 7.48 |
| 4B 灰度中位数 | 12.79 | 14.71 |
| 4H 灰度中位数 | 15.97 | 17.41 |

颗粒反差更接近扫描，但两笔的明暗误差都增加了。保留两种选择。另测 320、640、960 像素方形画布的水平、垂直、斜向细线。两种纸的细笔尖在 104950 个有效采样位置中均有 193 个近白点。

![左列素描纸，右列粗纹纸](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-texture-sheet.png)

**画面复查**　《雪岭》使用 1140 × 700 白纸，128 条输入展开为 256 笔。第一版灰面太碎，前景有明显的截断。后续降低宽笔颗粒强度、收窄边缘、加深山体背光面。最终版暗部仍偏花，树形和岩面重复。下一次固定笔迹，试着让积粉随压力填平部分纸纹，观察颗粒反差和中间调能否同时改善。

![雪岭](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-ridge.png)

**性能与一致性**　同一 release 构建重画 126 笔《兰草》，三轮本机 MCP 绘制耗时中位数如下。另将预览缩到 640 × 360，只统计三张预览中至少一张黑度超过 10 的位置。粗纹纸的 4K、8K 相对 2K 平均灰度差为 0.199 和 0.244，95 分位均为 1。

| 纸张 | 2K | 4K | 8K |
|---|---:|---:|---:|
| 素描纸 | 0.148 秒 | 0.308 秒 | 1.232 秒 |
| 粗纹纸 | 0.157 秒 | 0.340 秒 | 1.484 秒 |

新纸张有额外成本，默认选择保持不变。用第十四轮脚本对照前后构建，旧素描纸的 8K 追加耗时中位数为 0.432 → 0.444 毫秒，三档原图和预览文件摘要一致。165 个常规测试、1 个独立高内存测试、47 张示例像素复现及撤销重做通过。

**兼容性**　MCP 仍用 `paper`。核心库将原 `sketch` 布尔字段合并到 `texture: GraphiteTexture` 枚举。读取旧工程兼容缺省值和历史布尔值。直接构造 Rust 指令需改用相应枚举值。新保存的工程使用具名纹理，旧版引擎可能忽略该字段。

[笔迹参数](examples/graphite-ridge.json) · [粗纹纸用法](draw-curves.md#粗纹纸) · [复测脚本](../scripts/check-graphite-texture.py)

```powershell
python scripts/check-graphite-texture.py zzbuild/release/storyseed.exe --paper zzbuild/graphite-sousa.pdf --scales --hairlines
```

### 第十六轮压力与石墨沉积

本轮检验同一张粗纹纸上能否兼顾浅灰的颗粒和重压叠画时连贯的暗面。保留 `textured`，新增可选项 [`layered`](draw-curves.md#叠画与积粉)。两者共用纤维形状。软铅宽笔反复压过时，按接触强度、同笔回描和纸面已有的浮粉量，逐渐减弱纸纹对落粉的影响。新增的累计量保存在当前绘制条带，每个启用往返堆积的临时像素多用 8 字节，画布无需另外保存一层数据。这里没有模拟铅粉横向移动。

| 原粗纹纸 | 开启积粉 |
|---|---|
| ![渡鸦原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-textured-raven.png) | ![渡鸦重画](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layered-raven.png) |
| ![雪岭原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-ridge.png) | ![雪岭重画](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layered-ridge.png) |

《渡鸦》用 [128 条指令](examples/graphite-layered-raven.json) 展开为 253 笔。两版只换纸张，眼部反光与部分羽丝用白色笔迹覆盖。脸颊的白斑减少，但喉部有些发闷，颈部下缘的笔头仍然重复。《雪岭》沿用原作的 [256 笔](examples/graphite-layered-ridge.json)，东侧山面（横坐标 589–655，纵坐标 180–364）平均灰度从 140.12 到 139.36，水平方向相邻像素的平均绝对灰度差从 21.36 到 19.78。整幅画上的变化比重压试色块小。

#### 压力与遍数

固定 960 × 640 画布、94 像素扁锋、颗粒强度 0.62，分别用 2B、4B、6B 比较四档压力和四档遍数，区分单笔往返和分笔叠画，共 96 对色块。每格取中心 104 × 28 像素。相同条件下两种纸张取样位置一致。不同格子的纸纹有差异，另用核心测试在固定位置改变压力。下表为 4B，数值为平均灰度 / 灰度标准差。灰度越小越暗，标准差越小表示这块区域越均匀。

| 压力与画法 | 粗纹纸 | 开启积粉 |
|---|---:|---:|
| 0.12 单遍 | 213.3 / 27.4 | 213.3 / 27.4 |
| 0.12 分八笔 | 105.3 / 62.5 | 105.3 / 62.5 |
| 0.92 单遍 | 135.8 / 65.1 | 136.4 / 48.0 |
| 0.92 单笔经过八遍 | 65.7 / 51.2 | 49.7 / 22.9 |
| 0.92 分八笔 | 64.1 / 50.3 | 40.2 / 7.1 |

[分笔原图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-textured-coats-4b.png) · [分笔积粉](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layered-coats-4b.png) · [单笔原图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-textured-returns-4b.png) · [单笔积粉](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-layered-returns-4b.png)

#### 实物对照与取舍

复用本地校验过的 [Sousa 与 Buchanan 图 21(a) 上排实物扫描](https://visgraf.impa.br/Courses/npr07/materials/2%20lapis/Observational%20Models%20of%20Graphite%20Pencil%20Materialspdf.pdf#page=16)。固定区域的灰度标准差如下。

| 区域 | 扫描 | 粗纹纸 | 开启积粉 |
|---|---:|---:|---:|
| 4B | 61.18 | 55.54 | 55.31 |
| 4H | 18.05 | 15.08 | 15.08 |
| 交叠 | 35.23 | 36.04 | 35.83 |

沿两条笔迹统计，4B、4H 的灰度中位数平均绝对误差分别保持 14.71 和 17.41。第一版直接按接触强度的三次方调节积粉，4B 颗粒反差误差从 7.05 升到 7.44。给轻触留出余量后，4B 为 7.07，仍略逊于原版。4H 从 7.48 降到 7.39。该实物没有对应的重压八遍记录，不能据此认定暗部越平滑就越真实。下一步要检查重压时保留多少细碎亮点，避免暗部失去层次。

#### 性能与复测

本地 Release 经 MCP 绘制 126 笔《兰草》，三次计时中位数如下。系统负载波动明显，8K 粗纹纸为 1.987–2.379 秒，积粉为 1.911–2.242 秒，暂不判断提速。

| 纸张 | 2K | 4K | 8K |
|---|---:|---:|---:|
| 粗纹纸 | 0.228 秒 | 0.762 秒 | 2.286 秒 |
| 开启积粉 | 0.273 秒 | 0.516 秒 | 2.029 秒 |

统一看 640 × 360 预览，只统计任一尺寸黑度超过 10 的位置。开启积粉后，4K、8K 相对 2K 的平均绝对灰度差分别为 0.193、0.230，95 分位均为 1。第十四轮旧画稿编辑脚本对照前后构建，三档原图和预览摘要相同。单轮 8K 追加一笔中位数为 0.575 → 0.604 毫秒，预览为 90.5 → 105.4 毫秒，后续仍需复测。169 个常规测试、独立高内存超采样测试和 54 张石墨示例的像素复现、撤销、重做通过。

```powershell
python scripts/check-graphite-settling.py zzbuild/release/storyseed.exe --full --paper zzbuild/graphite-sousa.pdf --output output/settle16
python scripts/check-graphite-settling.py zzbuild/release/storyseed.exe --scales
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

### 第十七轮纸擦笔与暗部层次

本轮增加 [纸擦笔](draw-curves.md#纸擦笔)。同一图层中，擦笔把一部分浮粉移至行进方向上沉积较少的位置，保留纸面压痕。按路径长度取样，两个移动距离各自累计小数位移。以相反顺序遍历接触区，避免浮粉在一次移动中反复被带走。擦笔复用原来的沉积记录，不分配整张临时画布。原有通用像素涂抹指令保持不变。

| 调整底稿，221 笔 | 同一底稿插入 27 笔擦拭，共 248 笔 |
|---|---|
| ![渡鸦底稿](examples/graphite-stump-control.png) | ![渡鸦擦拭](examples/graphite-stump-raven.png) |

[对照稿](examples/graphite-stump-control.json) 和 [擦拭稿](examples/graphite-stump-raven.json) 去掉擦笔后指令相同。两版都修改了第十六轮的铺灰强度和羽毛排列，眼部高光与部分羽丝仍用白色覆盖。喉部取 x=452–586、y=312–385。用灰度 ≤38 作为接近本图铅笔底色的阈值。颈部取 x=540–729、y=430–559，计算水平相邻像素的平均绝对灰度差。

| 版本 | 喉部接近底色的比例 | 喉部平均灰度 | 喉部标准差 | 颈部相邻灰度差 |
|---|---:|---:|---:|---:|
| 第十六轮 | 72.10% | 38.29 | 3.60 | 4.57 |
| 调整底稿 | 36.78% | 42.96 | 7.03 | 6.08 |
| 加入纸擦笔 | 32.27% | 42.99 | 5.76 | 3.88 |

底稿调整贡献了大部分暗部变化。擦笔使颈部斑纹变柔和，也损失了一部分局部反差。若铺灰已经完全均匀，擦笔无法凭空制造明暗。颈部羽丝仍显生硬，头部轮廓有浅色晕边。下一步优先练习留白和分组铺灰，控制擦拭范围。暂缺同纸张、同压力的实物擦拭样本，以下只验收引擎行为。

#### 擦拭方向和分辨率

[6B 试色](examples/graphite-stump-sheet-960.png) 在同一位置分别绘制带擦笔与去掉擦笔的版本，每格用黑度加权求横坐标的重心差，向右为正。960 × 540 试色中压力为 1 时，向右擦一次、向左擦一次、向右擦三次的位移分别为 +6.66、−6.59、+14.54 像素。三档压力下移动量逐步增加，白底各格总黑度保持一致。

原先每次接触独立取整，4K 按比例折回 960 宽后最大偏差为 1.09 像素。保留小数余量后，2K、4K、8K 相对 960 宽试色的最大偏差为 0.0234、0.0235、0.0163 像素。这里只比较水平位移，未检验所有曲线路径。一次 Release 复测中，8K 的 12 笔底稿耗时 1.24 秒，加入 15 次宽幅擦拭后为 3.73 秒，宽笔反复擦拭仍有明显成本。

#### 兼容性和复测

第十四轮的旧画稿在本轮初版与上一版之间交替测量各五次，8K 预览中位数分别为 84.49 和 84.69 毫秒，十次总范围 65.59–155.04 毫秒，原图及预览摘要各自一致。没有足够证据判断提速或回退。最终构建通过 174 个常规测试、1 个单独运行的高内存测试及 57 张示例回放，包含预演、逐像素复现、撤销和重做。

新增 `graphite_smudge` 指令，旧版无法识别。擦笔依赖底稿，局部遮挡分析不能跨过擦笔。移动的是浮粉估计量，颜色来自同层已合成的像素，同层其他颜色可能受到影响。透明度按像素对守恒，混色受 8 位舍入精度限制。

```powershell
python scripts/check-graphite-stump.py zzbuild/release/storyseed.exe --scales
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

### 第十八轮橡皮提亮

![白羽](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-plume.png)

[《白羽》笔迹](examples/graphite-lift-plume.json)的 126 条输入展开为 41 笔 6B 和 215 笔可塑橡皮。先铺深灰，再用宽擦痕提起羽片，细擦痕刻出羽轴和羽丝。没有使用白色颜料，羽丝的间距和弧度仍显得规律。

| 《渡鸦》去掉白色笔迹，194 笔 | 沿原白色笔迹提亮，248 笔 |
|---|---|
| ![底稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-base.png) | ![提亮](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-raven.png) |

保留 167 笔石墨和 27 笔纸擦笔。把原来的 54 笔白色笔迹换成 `lift`，路径、宽度、压力保持不变。眼部小区（x 445–465，y 232–242）峰值灰度从 49 升到 255。峰值只说明局部能露出纸色。没有同条件实物样本，仍待验证提亮的自然程度。

#### 试色与分辨率

[试色图](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-sheet.png)用 6B 和积粉纸铺底，每个位置与自身未擦时比较。按画幅等比缩放笔宽与取样区。宽擦痕在中心 144×6 区域测量平均灰度增量占原灰度到白纸差值的比例。960×540、2K、4K、8K 四档均得到下表结果，保留一位小数。

| 压力 | 一遍 | 两遍 | 四遍 |
|---|---:|---:|---:|
| 0.18 | 15.7% | 28.8% | 49.4% |
| 0.42 | 36.8% | 60.3% | 83.6% |
| 0.70 | 61.3% | 85.2% | 97.6% |
| 1.00 | 88.1% | 98.3% | 100.0% |

细线在 960 宽时笔宽为 2 像素。沿垂直于笔迹的方向累加灰度增量，折算到 960 宽后沿线取平均。改用像素内覆盖面积估计后，满压力单次结果趋于一致。

| 满压力细线累计提亮量 | 960 | 2K | 4K | 8K |
|---|---:|---:|---:|---:|
| 初版一遍 | 196.0 | 155.6 | 159.5 | 159.3 |
| 改进后一遍 | 159.3 | 159.3 | 159.3 | 159.3 |
| 改进后四遍 | 247.3 | 219.7 | 216.8 | 212.5 |

四遍时 960 宽比 8K 高 16.4%，2K 高 3.4%。下一步检查亚像素覆盖反复叠加的误差，同时复测斜线和弯曲羽丝。

#### 性能、兼容与验证

石墨和纸擦笔按需记录接触区域的原底色。32×32 像素块为纯色时只存一个颜色值，多色块存 4 KiB 像素。覆盖完整彩色底图时额外开销可能接近一张 RGBA 画布。橡皮以 32 行为一带，单笔只采用最强接触。保留硬铅压痕，混合铅笔的浮粉量为近似值。换用其他画种会中断记录。旧画稿可回放，含 `graphite_lift` 的新工程需要新版引擎。[可塑橡皮教程](draw-curves.md#可塑橡皮)

旧画稿在上一版与本轮初版的本地 Release 构建间交替跑三轮，每轮 8K 追加 24 条局部细线。单笔中位数从 0.490 到 0.435 毫秒，640 宽预览从 72.415 到 64.686 毫秒，原图和预览摘要一致。样本量有限，暂不判断提速。另一次 8K 试色仅铺底 12 条宽石墨笔迹就用了 23.513 秒，未计擦拭，大面积铺底需要单独评估。

180 个常规测试和 1 个独立高内存测试通过。61 张示例均通过本地 MCP 逐像素复现和撤销重做。

```powershell
python scripts/check-graphite-lift.py zzbuild/release/storyseed.exe --scales
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

### 第十九轮反复提亮与宽笔铺灰

![月下芦苇](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lift-moon.png)

[《月下芦苇》](examples/graphite-lift-moon.json)的 128 条输入展开为 154 笔 6B 石墨和 99 笔可塑橡皮。91 笔橡皮使用多遍提亮。没有添加白色颜料。第一稿暗面过重，降低铺底颗粒和压力后，远山与前景分开了。水面明暗仍有成排的长线，穗头边缘过于相似。

#### 同一细线擦四遍

分笔擦拭每次都按整像素更新浮粉。若细线只覆盖半个像素，后续擦拭会反复影响另外半个像素。新增 [`passes`](draw-curves.md#沿原路反复提亮) 在同一个接触位置先计算多遍后的残余比例，再对细线横截面积分，最后只写一次像素。沿用每笔最强接触点，宽擦痕中心采用点采样。新增临时数据仅在多遍时分配，限制在 32 行内。

| 细线累计提亮量 | 960 宽 | 2K | 4K | 8K |
|---|---:|---:|---:|---:|
| 水平分四笔 | 247.3 | 219.7 | 216.8 | 212.5 |
| 水平合为一笔 | 212.4 | 212.5 | 212.5 | 212.4 |
| 斜线分四笔 | 41400.0 | 35985.7 | 35217.2 | 34579.1 |
| 斜线合为一笔 | 34666.0 | 34597.0 | 34592.8 | 34588.3 |
| 变压曲线分四笔 | 32137.0 | 28353.1 | 27854.4 | 27398.1 |
| 变压曲线合为一笔 | 27377.0 | 27390.5 | 27396.1 | 27383.6 |

水平沿用第十八轮满压力的单位长度测量。斜线和曲线采用带小数偏移的坐标，分别对整条擦痕的灰度增量求和并除以缩放倍数的平方。同形状逐行比较。宽擦痕的 12 组恢复率与上轮一致，保留一位小数。这组实验只检验分辨率一致性，尚未实物标定。多笔独立擦拭仍有偏差。旧工程缺省按一遍重放，直接构造 Rust 指令需补 `passes: 1`。使用多遍请用新版引擎。

#### 宽笔性能

按相邻线段的投影关系提前排除不会接触的行列，边界留一像素供原有判断复核。两版 Release 交替运行三轮，只计本地 MCP 的绘画调用，另行比较整幅 RGBA 摘要。每组前后六次摘要一致。

| 画面 | 旧版三次（秒） | 新版三次（秒） | 中位数变化 |
|---|---|---|---|
| 8K 水平铺灰 12 笔 | 8.730、8.001、12.261 | 5.456、4.384、8.878 | 8.730 → 5.456 |
| 1024×512 四种笔尖转折 | 0.116、0.118、0.123 | 0.098、0.094、0.094 | 0.118 → 0.094 |

8K 耗时波动较大。另一次完整试色中，8K 铺灰 5.956 秒，24 条橡皮路径共 1.273 秒。两种擦拭方式的指令数不同，不用这个数字推算单笔提速。

183 个常规测试、1 个独立高内存测试通过，63 张示例通过预演、像素复现、撤销和重做。教程示例也已单独运行。

```powershell
python scripts/check-graphite-lift.py zzbuild/release/storyseed.exe --scales
python scripts/check-graphite-lift.py zzbuild/release/storyseed.exe --scales --paths
# 加 --separate 可复测分笔方式。下一项需要先保留上轮的本地可执行文件。
python scripts/bench-graphite-sweep.py zzbuild/baseline19.exe zzbuild/release/storyseed.exe
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

### 第二十轮石墨柔边与免费模型测试

| 原笔尖 | 按景深调整柔边 |
|---|---|
| ![原笔尖](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-lake-hard.png) | ![雾湖独钓](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feather-lake.png) |

《雾湖独钓》由本地编写的 122 条输入展开为 200 笔石墨和 50 笔橡皮。两份参数逐项核对，仅改变 [`feather`](draw-curves.md#石墨柔边)。山体交界的硬边减弱，天空不再有清晰的笔宽轮廓。山形仍偏圆，远山部分细节过软，人物与船的接触处尚可细化。

#### 试色与判据

[四笔对照稿](examples/graphite-feather-control.json)先画三条 6B 灰带，再对第三条局部提亮。测量使用提亮前画布，取中间三分之一宽度的逐行平均黑度。下表各项按原笔尖、半柔边、全柔边排列。距离折算至 540 像素高，最大下降量在相距一个折算像素的两点间测量。

| 画布宽 | 中心黑度 | 黑度由中心值的 50% 至 10% 的过渡宽度 | 最大黑度下降 |
|---|---|---|---|
| 960 | 118.31 / 117.81 / 119.52 | 1 / 5 / 10 | 50.53 / 10.87 / 6.41 |
| 2560 | 118.57 / 118.43 / 119.03 | 0 / 5.25 / 9.38 | 72.35 / 10.97 / 6.68 |
| 3840 | 118.53 / 118.38 / 119.07 | 0 / 5 / 9.25 | 74.05 / 10.96 / 6.76 |
| 7680 | 118.57 / 118.43 / 119.04 | 0.12 / 5.12 / 9.38 | 74.38 / 10.99 / 6.78 |

初测采用 90% 至 10% 的宽度，960 宽得到 14、11、19，未按预期递增。原笔尖内部已有连续的浓淡变化，靠外才急降，因此补测外圈和最大下降量。脚本仍打印原指标。宽度按落入区间的行数计算，0 表示采样跳过整个区间。这些数据衡量渲染过渡，不能证明实物还原度。低于两个像素半径的接触会减弱柔边，极细线仍需在目标分辨率检查。

#### OpenCode CLI

OpenCode 2.4.1 在独立临时目录中用同一道四笔题分别请求 `opencode/nemotron-3.5-lightning-free` 和 `opencode/mimo-v2.6-flash-free`。两次均返回 HTTP 429，错误为 `provider.free-limit`。未取得模型答案，未走付费模型。模型能力与成功率尚无结论。[原题和错误记录](graphite-opencode.json)与本地对照稿分开保存。

下列命令只做本地测量。省略 `--answer` 使用对照稿。有模型原始 JSON 时加 `--answer 文件路径`，先检查笔数、坐标、间距和参数，再用本地 MCP 渲染并测量。无需再次调用模型即可重复验收。

```powershell
python scripts/check-graphite-feather.py zzbuild/release/storyseed.exe --scales
python scripts/bench-graphite-sweep.py zzbuild/baseline20.exe zzbuild/release/storyseed.exe
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

#### 性能和工程兼容性

8K 旧稿铺灰 12 笔，前后版本交替测三轮，旧版耗时 6.705、10.432、13.486 秒，新版 7.353、6.266、15.069 秒。六次像素摘要相同。两组波动很大，不能由中位数推断提速。新版含三个柔边档位的 8K 试色底稿单次绘制 5.841 秒。柔边参与笔尖接触计算，不增加逐像素常驻数据。旧工程缺省为 0，直接构造 Rust 石墨指令需加 `feather: 0.`。新画稿的柔边效果需新版引擎。

186 个常规测试和 1 个独立高内存测试通过。66 张示例完成预演、逐像素复现和撤销重做。柔边教程单笔示例另行实测通过。

### 第二十一轮单侧柔边

![风过沙脊](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-edges-dunes.png)

[风过沙脊](examples/graphite-edges-dunes.json)用 119 条输入展开成 126 笔，61 笔分别控制左右柔边。沙脊与背坡能在一笔内分开，近景细纹的间距和走向仍过于一致。另取《雾湖独钓》250 笔做对照，仅把其中 13 笔改成左右不同的柔边。山脊轮廓变清楚了，山形仍偏圆。两张习作都由本地引擎绘制。上轮 OpenCode 免费模型两次返回 429，本轮未发起外部模型调用，没有新增模型成绩。

[湖景原稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-feather-lake.png) · [单侧柔边湖景](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-edges-lake.png) · [湖景笔迹](examples/graphite-edges-lake.json) · [教程](draw-curves.md#单侧柔边)

#### 边缘与转折

沿运笔方向区分左右，端部平滑衔接，急转处按转向识别外侧。增加了笔端、135 度转角、反向换边、双侧等值与单值一致、工程恢复和超采样测试。原 JSON 中单值或省略的行为保留。数组需要新版引擎，直接构造 Rust 石墨指令时原数值改为 `GraphiteFeather::Uniform(value)`，两侧分别设置用 `GraphiteFeather::Sides([left, right])`。没有新增常驻逐像素缓存。

运行 `python scripts/check-graphite-edges.py zzbuild/release/storyseed.exe --scales --output output/edges21`。[四笔试色](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-edges-960.png)使用满压 6B 普通笔尖，关闭颗粒。四档水平直线中段的硬边与未柔化对照逐像素一致，交换左右可镜像，反向并换边能复现同一中段。第二笔按照黑度落在峰值 10% 到 50% 区间的行数衡量过渡，统一折算为 540 像素高。

| 画布 | 上沿行数 | 下沿行数 |
|---|---:|---:|
| 960 × 540 | 0 | 12.000 |
| 2560 × 1440 | 0 | 12.375 |
| 3840 × 2160 | 0 | 12.250 |
| 7680 × 4320 | 0 | 12.500 |

上沿为 0 表示未采到区间内的像素。此测量只验证边缘控制与缩放一致性，未做实物标定或专业盲评。

#### 性能与回放

用 `scripts/bench-graphite-sweep.py` 交替测试旧稿。8K 宽笔铺灰 12 笔，旧版 8.413、6.064、6.924 秒，新版 5.502、5.453、5.268 秒。1024 × 512 四笔尖转折中位数从 0.156 秒到 0.151 秒。相同任务的像素摘要一致。数据波动较大，尚未单独测出左右不同的柔边开销。

189 个常规测试和 1 个独立高内存测试通过。69 张示例通过本地 MCP 逐像素复现和撤销重做，教程示例单独验证通过。

### 第二十二轮顺着轮廓控制疏密

#### 同一幅画的输入量

| [前一稿](examples/graphite-edges-dunes.json) | [六组沙纹](examples/graphite-spacing-dunes.json) |
|---|---|
| ![旧沙纹](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-edges-dunes.png) | ![新沙纹](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-spacing-dunes.png) |

《风过沙脊》前 36 条和末 40 条输入相同。中间 43 笔沙纹从逐条描述改成 6 组首尾线，整幅画的输入从 119 条减到 82 条，展开后两稿均为 126 笔。按紧凑 JSON 计算，沙纹部分从 8,961 个字符降至 1,638 个。路径、轻重和分组都调整过，字符数只衡量这次改稿的描述长度，不能换算为模型节省的 token 或画质分数。局部有了疏密，但亮纹仍显得像弦。

#### 换题材看取舍

| [银杏初稿](examples/graphite-spacing-ginkgo-draft.json) | [第三稿](examples/graphite-spacing-ginkgo.json) |
|---|---|
| ![银杏初稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-spacing-ginkgo-draft.png) | ![银杏第三稿](https://raw.githubusercontent.com/timtiger/storyseed/2273bb43f9c14b5b0f2c8efbb2d670d93f4557e8/docs/examples/graphite-spacing-ginkgo.png) |

初稿 233 笔。粗纹反差过强，细线间的空白和暗纹交替，像扇骨。第二稿减轻线条、铺灰、局部提亮。第三稿调整叶片倾斜、叶缘破口和明暗，123 条输入展开为 256 笔。右侧叶脉的终点仍过齐，叶柄与叶片交界的暗部拥挤。三稿均由助手编写笔迹并用本地 MCP 渲染，修改依赖看图后的判断，本轮没有外部小模型成绩。

#### 可复现实验

[疏密教程](draw-curves.md#两条曲线之间的疏密) · [三组试笔](examples/graphite-spacing-960.json) · [测试脚本](../scripts/check-graphite-spacing.py)

`repeat.to` 在首尾笔对应的关键点之间插值，每条路径按自身长度重新采样。先把内部序号最多移动 0.42 个间隔，再按 `bias` 调整疏密，保留首尾。相对进度始终递增，但这不保证曲线不相交。引擎沿用普通笔迹和采样总量限制。

运行 `python scripts/check-graphite-spacing.py zzbuild/release/storyseed.exe --scales`。三组各 14 笔，固定中间关键点的横坐标，关闭颗粒，测量该处每条线的黑度重心。四档均检出 42 条线。误差折算为 960 × 540 的像素。耗时为本机单次 draw_curves 调用，未计导出。

| 画布宽度 | 截面最大偏差 | 42 笔耗时 |
|---|---:|---:|
| 960 | 0.083 px | 6 ms |
| 2560 | 0.039 px | 26 ms |
| 3840 | 0.019 px | 64 ms |
| 7680 | 0.010 px | 209 ms |

这项实验只检查受控条件下的几何精度。画质仍需在未参与调整的新题目上检验。下一次先看缩略图能否读懂体积和光向，再检查原尺寸的边线、断续和留白。保留首稿与每次修改，分别记录模型自主完成、引擎反馈和人工干预。专业盲评和小模型独立泛化仍待验证。

194 个常规测试、1 个独立高内存超采样测试通过。73 张示例通过预演、逐像素回放和撤销重做。另核对了本地 MCP 工具参数和教程中的 12 笔示例。
