# StorySeed 石墨临摹与调压

`scripts/graphite_study.py` 是一个本地命令行工具。它读取明暗和方向，用 StorySeed 的标准输入输出 MCP 接口逐层画曲线。参考图只用于分析和测量。打开工程或回放笔路无需原图。

每一笔都有路径、宽度、不透明度和沿路径的压力。输入图无法确定原作者何时提笔、先后顺序或使用的力度。输出适合研究和修改，不能用来鉴定原作笔迹。

## 输入与运行

需要 Python 3.10 以上和 StorySeed 可执行程序。分析扫描图需要 NumPy、OpenCV 和同目录的 `assess_graphite.py`。本轮用 Python 3.12、NumPy 2.4.2 和 OpenCV 5.1.0。独立回放只需 Python 标准库和 StorySeed。以下命令从仓库根目录运行，输出目录须为新路径。

```powershell
cargo build --release --locked -p storyseed-mcp
python scripts/graphite_study.py zzbuild/release/storyseed.exe scan.jpg output/first
python scripts/graphite_study.py zzbuild/release/storyseed.exe output/first/plan.json output/replay --replay
```

分析使用不带透明通道的 8 位灰度或 RGB 图。裁切使用存储的像素方向，忽略 EXIF 旋转。可先取局部，避开裱框、题字及印章。画布长边默认 1440，两边各限 64 到 4096。纸色默认取目标尺寸灰度的第 85 百分位。暗色占比很高时，可从空白处读数，用 `--paper` 指定 64 到 255 的灰度。

| 选项 | 用途 |
|---|---|
| `--crop X Y W H` | 在原图像素坐标中取矩形，原点在左上角 |
| `--side 2304 --budget 13500` | 设长边与基础笔数上限。缺少线索时允许少画 |
| `--seed 762` | 固定排线起点的随机种子，默认 762 |
| `--match-paper` | 从裁切区估计一种底纸颜色。石墨颜色仍固定 |
| `--rounds 8` | 最多做八轮调压，设为零保留初稿 |
| `--from-plan PATH` | 读取此前生成的 plan.json，沿用其画布、纸色和已有笔路。原图和裁切须与规划时相同 |
| `--extra 6000` | 允许额外补至多 6000 笔。默认不补，基础加补笔上限十万 |
| `--polish 5` | 补笔确实被保留后，对全稿再调压至多五轮。默认关闭 |
| `--optical` | 实验对照。用对数浓度代替明暗覆盖率进行调压 |

复现丢勒《犀牛》的小稿实验。原图取[美国国家美术馆藏品页](https://www.nga.gov/artworks/47903-rhinoceros)的[长边 3600 像素版本](https://api.nga.gov/iiif/a405d06a-f9b5-4ef9-9509-d27b4ac89bce/full/!3600,3600/0/default.jpg)，命令中以 `rhino.jpg` 表示该文件。

```powershell
python scripts/graphite_study.py zzbuild/release/storyseed.exe rhino.jpg output/eye --crop 2180 760 1360 1600
python scripts/graphite_study.py zzbuild/release/storyseed.exe rhino.jpg output/eye-log --crop 2180 760 1360 1600 --from-plan output/eye/initial.json --optical
python scripts/graphite_study.py zzbuild/release/storyseed.exe rhino.jpg output/eye-warm --crop 2180 760 1360 1600 --side 3072 --budget 24000 --match-paper --extra 6000 --polish 5
```

前两次从相同的 4800 笔出发。第三次加大画布、换底纸并增加用笔，需单独看。放大裁切区不会增加馆藏图本身的信息量。

## 输出和修改

- `Study/` 是可打开的工程。最终图为 `Study/exports/study.png`，工程内不放参考图。创建工程后检查撤销再重做、导出和重开的一致性。
- `initial.json` 是新规划的原始方案，`plan.json` 是成稿方案。使用 `--from-plan` 时直接保留给定的原始文件。方案中的 `groups` 记录各层首笔的零基下标。
- 各层 PNG 来自同一个真实画布的阶段输出。调压会重画已有笔迹。每次试画后计算误差，升高或持平就保留上轮。
- `passes.json` 记录调压的接受与拒绝。`diagnostics.json` 包括前后测量、补笔和复调记录，以及最多五处偏差热点。空白图没有有效的笔迹区时，相应指标为 null。
- `--replay` 将指定的输出目录直接建成工程，避免重算图像或调压。不同版本的引擎或数学库可能改变结果。

热点中的 `canvas_xywh` 采用输出画布像素坐标。`check_missing_marks` 表示偏浅，应先检查缺线和阴影。`check_excess_pressure` 表示偏深，应复查重叠和压力。`check_alignment` 表示附近同时有偏深、偏浅区域，先看轮廓位置。提示只说明检查方向，不能识别物体或判断艺术水平。

## 处理暗背景和连续明暗

油画和照片的大面积阴影可能先用完排线预算，脸颊等浅灰区域只剩轮廓。可选的 `--crosshatch` 把四次排线分布到整张纸上，方向依次为 −25°、38°、−61°、12°。每次实绘后测量还缺多少石墨。每笔按路径上的明暗改变压力，控制点、起止位置和纸纹仍保留在工程中。方向固定的代价是放大后可能有斜纹，稀疏线稿通常可沿用默认画法。

以下参数用于[达·芬奇肖像](https://www.nga.gov/artworks/50724-ginevra-de-benci-obverse)的单色实验。取相同原图，先用默认排线，再比较交叉排线。

```powershell
python scripts/graphite_study.py zzbuild/release/storyseed.exe portrait.jpg output/priority --paper 234 --map-tones 58 .72 --align 5
python scripts/graphite_study.py zzbuild/release/storyseed.exe portrait.jpg output/cross --paper 234 --map-tones 58 .72 --align 5 --crosshatch
```

`--map-tones 58 .72` 可独立使用。画布尺寸的灰度第 0.5 到 99.9 百分位被映射到灰阶 58 至纸白 234，中间使用 0.72 次幂提亮。这样做是为了让深色背景也落在铅笔能表现的范围内。诊断的参考目标也跟着变化，**只比较使用相同映射、取景和尺寸的结果**。给已有计划再调压时须重复传入相同的 `--map-tones`，原笔路已经保留，省去 `--crosshatch`。直接 `--replay` 无需任何分析参数。

## 在画面上查看笔路

```powershell
python scripts/graphite_trace.py zzbuild/release/storyseed.exe output/first/plan.json output/paths --step 96 --expected output/first/Study/exports/study.png
```

完整保留 `frames` 目录与 `index.html`，用浏览器打开页面。点选线条，查看起点、控制折线和沿途压力。选择笔号时，底图切到包含这一笔的首个实绘帧。直接打开 `index.html#30` 则在成稿上放大第 30 笔。红色折线仅标明路径，实际笔尖扩散和纸纹可在底图中观察。

前六笔各保存一帧，之后按间隔和分层边界取帧。省略 `--step` 时，以约 50 等分为基础取帧。用 `--step 1` 可逐笔保存，长画稿会占用大量磁盘。可选的 `--expected` 会检查末帧和指定 PNG 的字节是否一致。生成回放只需 Python 标准库和 StorySeed，观看时只需浏览器。

## 微调落笔位置

如果眼睑或屋檐旁出现一深一浅两道偏差，先核对取景，再试以下两种改法。两者都从同一张画稿出发，最多再试画五次。

```powershell
python scripts/graphite_study.py zzbuild/release/storyseed.exe scan.jpg output/weight --from-plan output/first/plan.json --rounds 5
python scripts/graphite_study.py zzbuild/release/storyseed.exe scan.jpg output/position --from-plan output/first/plan.json --rounds 0 --align 5
```

第一种只改轻重。第二种还会移动控制点，保持笔数、顺序、宽度和每笔控制点数。若原作有裁切，两次都应传入同样的 `--crop`。默认关闭微调，可设 1 到 20 轮。它在调压和可选补笔完成后运行，与 `--optical` 互斥。每次调用从微调开始前的坐标算起，每点最多移动 2 个画布像素。反复把输出用作新输入会重置这个限制。

微调用渲染图的亮度梯度估算局部偏移，在同一笔上平滑，遇到宽笔减小位移。再略微增强中等尺度的明暗对比，估算新的笔压。接受与否仍对照原始目标，第一次未改善就停止。原图和评估坐标始终固定。这个过程可能增加多余边缘，使用前后需同时比较局部和整幅。输出包含 `before-align.png` 和通过的 `alignNN.png`。在 `diagnostics.json` 的 `alignment` 中可查看每轮试画的接受状态、综合误差和累计位移。

## 算法依据

1. 在纸面相对浓度上找细长暗线的中心，沿两侧延伸。平坦处参考较大范围的梯度方向来排线。每一层都读取真实渲染结果，用剩余明暗差指导后续笔迹。
2. 以笔宽选择采样范围。按该范围的平均明暗比调整整笔不透明度，再用沿途偏差改变压力。邻点平滑限制在单笔之内。原有曲线坐标和次序保持不变。
3. 黑白相间的木刻让旧版调压暴露出问题。先取对数再平均，会使黑线相对相邻的纸白占得过重。新版调压先用纸面和石墨之间的灰度差归一化，再在笔宽范围内平均。规划仍在浓度空间中进行。
4. 可选补笔只在缺少局部暗纹处尝试。整批试画不改善就减半不透明度再试，仍不改善则舍弃。补线会改变邻近明暗，因此可以在补笔后再调一次全稿。
5. 试画筛选用全尺寸灰度误差。原始、平滑尺度 2、进一步平滑尺度 6 和细节分量的绝对误差权重依次为 0.2、0.4、0.2、0.2。它与[独立评画报告](assess-graphite.md)的分项读数用途不同。综合误差下降不能保证每一项都改善。

命令行诊断先把原图缩放到画布再缩至约一半，便于直接定位。画册的独立对照统一把原作取景区和画布分别缩至同一评估尺寸。因此两处数值会有少量差异，复测时须固定取样流程。

## 验证

```powershell
python scripts/test-graphite-study.py zzbuild/release/storyseed.exe
python scripts/test-assess-graphite.py
python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe
```

首条命令省略可执行程序会跳过真实渲染测试。最后一条使用仓库示例与 Pillow 做像素回归。处理高分辨率和大量笔路时，工程文件明显大于图片，建议先用默认参数检验取景。
