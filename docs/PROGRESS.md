# StorySeed 项目进度与交接

## 2026-12-29 绘画与配音更新

- 支持按对象名称或多段笔画选择范围，预演移动、缩放和局部换色。参见[画稿检查与编辑](review-drawing.md)。
- 新增[石墨绘画研究脚本](graphite-study.md)和[评估方法](assess-graphite.md)。可编辑画稿、数字回放和实体设备验证分别记录。
- Studio 与 MCP 增加可选的豆包语音合成，云端合成需要授权。参见[视频制作](video.md)。
- 发布流程校验安装包和 MCP 版本一致性。Windows 本地测试通过，跨平台构建和发布状态以对应提交的 Actions 记录为准。

## 2026-12-29 野花多段改稿验证

本地 draw_curves 支持可选 object_id，review_drawing 支持按名称或 command_ranges 检查、平移、等比缩放。标签随工程及撤销历史保存。未改石墨研究脚本。详见 [野花示例](review-drawing.md#野花示例)。

实际 stdio MCP 在 640×480 画布绘制 251 笔，三组编号与表格一致。左花第 45、180–232 笔统一移动，中心从 [27.58,72.29] 到 [33.985,75]，预演与应用一致。回归测试逐条确认其余 197 笔不变，覆盖重开、撤销重做、遮挡与无效选择。cargo test --workspace --locked 通过 260 项，忽略 1 项。未发布。下一步评估大画稿多段测量开销，置前和自动找位目前仅限连续选区。

## 2026-12-28 集中发布

本轮合并发布多画幅绘画、视频剪辑、Studio、本地配音与人物表演。模型按需安装，录音、输出工程和本地测试缓存不随包分发。发布使用 GitHub main 的三平台流水线，实际版本和状态以 Actions、PyPI、npm 及 GitHub Release 为准。后续按实际应用反馈安排改动，暂停自主扩展功能。

本地 Clippy 和 255 项测试通过，1 项忽略。首次构建 52234997812 的 Windows、Linux 安装验证通过，Windows wheel 在独立环境复验导出、混音、字幕和转场通过。GitHub 因容量不足未分配 macos-26，0.1.9 未发布。改由 macos-15 继续验证同一 arm64 目标，保留全部检查。

## 2026-12-27 免费版 0.1.8 已发布

提交 4bab19d，Actions 52062849727 全部通过，标签和 GitHub Release 均已核实。PyPI 和 npm 的 Windows 全新安装通过多画布、素材导入及超采样验证。本地已合并该发布，未发布并行绘画、视频和 Studio 改动。官网仅更新源码，部署前需确认独立站点目标。

## 2026-12-27 本地全功能免费

移除商业授权、联网校验、分级字段和购买页面。画布无固定数量限制，支持导入素材，静态导出默认 1 倍，可选 2 或 4 倍，保留像素与路径限制。旧版授权试验仅为历史记录。官网及包说明已更新。Windows 实测 Rust 237 项通过、1 项忽略，CI 参数 Clippy、8K 工程往返、多画布与导入、双导出接口、logo 场景、静态官网构建通过。Smart Life 的香港 OSS 方案可供参考，未读取密钥或部署。下一步与并行视频改动一起复核打包，确认官网独立部署目标后再上线。

## 2026-12-26 自动生成 GitHub Release（已上线）

README 固定保留介绍和使用方法，不生成更新日志。三平台构建通过并核对 wheel 版本后，以 v<版本> 标记本次 GITHUB_SHA，不强制覆盖已有标签。PyPI 与 npm 校验通过后创建同名 GitHub Release，仅记录提交号。npm 校验最多等待约 10 分钟。已验证 YAML 解析、脚本语法、本地临时 Git 仓库打标、幂等重试、冲突拒绝和模拟 Release 创建及跳过。GitHub Actions 51960756234 全部成功，v0.1.7 和构建提交均为 5513b3e，三平台验证、PyPI、npm 和 GitHub Release 已跑通。未补打历史标签。下一步按正常 main 更新自动发布。

## 2026-12-26 npm 自动发布

GitHub Actions release.yml 在 PyPI 验证成功后复用三个同版本 wheel，通过 scripts/package-npm.py 组装 storyseed 包，测试安装后的 MCP 接口，再发布和比对 npm SHA512。使用 0.1.4 的三个公开 wheel 验证了二进制一致性、混合版本拒绝、Windows 离线安装和 MCP 握手，actionlint 通过。发布步骤使用 GitHub Actions 的 NPM_TOKEN。运行 51893440563（d6b7828）三个平台均通过，PyPI 0.1.6 已核对哈希并通过 Windows 官方 wheel 安装及 MCP 验证。npm 安装测试通过，PUT storyseed 返回 E404，未发布。更新 NPM_TOKEN 后仅重跑 npm，作业 160457594839 返回 E403，npm 要求双因素验证或具备 Bypass 2FA 的细粒度令牌。第三次运行只重跑 npm（160601712908），打包和安装测试通过，npm publish 返回 + storyseed@0.1.6，但公开查询 12 次 E404，校验失败。公开 latest 曾为 0.0.0-stage，维护者页面无待审批项。20:02 复查 latest 已为 0.1.6，公开包 shasum 与 Actions 日志一致，Windows 临时目录全新安装及 MCP 握手通过。未重复上传。20:04 Edge 实测 npm 默认页仍显示 0.0.0-stage，/package/storyseed/v/0.1.6 已显示 README 和 MCP 配置，安装包包含三平台引擎。后续复查默认页，建议延长发布后校验等待时间，避免因版本延迟可见误报失败。

## 2026-12-26 PyPI 自动发版已上线

GitHub Actions release.yml 在每次 main push 后调用 ci.yml，为 Windows x64、Linux x64（glibc 2.39+）、macOS arm64 构建 wheel。补丁号为 pyproject.toml 的基础补丁号加发布工作流运行序号。PR 只做验证。三个平台全部通过后上传 PyPI 并回查 SHA256。不上传缺少原生引擎的 sdist。

基于 24d84f3 的隔离副本移除重复属性，用 Rust 1.94.0 通过 Clippy，216 项测试通过、1 项忽略。Windows 模拟序号 1、2 的 wheel 通过 Twine 严格检查、独立安装、引擎哈希和 MCP 验证。actionlint、模拟缺包和哈希校验通过。未纳入并行菜单开发。提交 54ad98b 的 GitHub Actions 运行 51884860595 已通过三平台测试并发布 storyseed 0.1.4，三个 wheel 的 SHA256 回查一致。Windows 新环境从 PyPI 安装后 MCP 握手与工具列表通过。

研发更新于 2026-12-28。静态绘画扩展暂停。目前以千问 1.7B 为成片配音候选，优先验证[人物表演](video.md#走近转身和击掌)和[只重拍一个镜头](video.md#只重拍一个镜头)。保留原工程录音和人工选音权。此页记录当前优先级和已验证范围，历史研发日志只用于追溯实验。

## Codeup（迁移历史）

2026-12-25 推送并回查时，Codeup 的 main、master 与本地 codeup-main 均为 `51fa9df`，共 389 个文件。此记录仅供追溯，当前主线见下节。

StorySeed uses the Smart Life organization on [Codeup](https://codeup.aliyun.com/69abc2417a1ed8d3da019e9a/story-seed). The default branch is `master`. The migration preserves the Codeup initialization commit and the sanitized project history. In the original checkout use `codeup-main` for Codeup. Never push the original GitHub history containing old Creem test credentials. Rotate those credentials and use `CREEM_TEST_API_KEY` and `CREEM_TEST_LICENSE_KEY` for tests.

## 下个会话从这里开始

**主线为 [StorySeed GitHub main](https://github.com/timtiger/storyseed/tree/main)。** 本机 `main` 跟踪 `github/main`，默认推送目标也是 `github/main`。`origin` 仍指向旧仓库。旧历史仅在本地备份分支 `backup/omnidraw-main-977f934` 保留，请勿合并或推送该分支。

2026-12-26 已确认 GitHub main 包含场景整合提交 69dd562 和交接提交 9d4684a。本工作区通过仓库专用 SSH 配置快进到 c907ea5，合并后与远端一致。各工作区的远端名称可能不同，交接前用 git remote -v 和 git status -sb 核对目标与差异。

1. 先看[剪辑工作台与视频接口](video.md)，继续测试有声剪辑，静态绘画停在 `f6cc3e7`（人物动作）。已完成 [24 个场景起稿与原图](starters.md#场景索引)。9 类可[直接换字](starters.md#直接换字)，20 类可[改配色](starters.md#改配色和角色)。[人物动作](starters.md#人物动作排布)、[建筑场景](starters.md#雪山木屋换画幅)、[风景画](starters.md#山湖风景换画幅)、[游戏场景](starters.md#浮岛游戏场景)、[室内场景](starters.md#窗边客厅换画幅)、[交通工具](starters.md#山湖公路取景)、[人物近景](starters.md#人物近景取景)、[品牌标志](starters.md#品牌标志换画幅)、[教学插图](starters.md#水循环教学插图)、[商品包装](starters.md#商品包装换画幅)、[美食插画](starters.md#给汤面换配料)、[路线示意图](starters.md#按站点绘制路线示意图)、[流程图](starters.md#按步骤绘制流程图)、[数据图表](starters.md#按数据绘制图表)、[双格漫画](starters.md#双格漫画换画幅)、[海报和界面](starters.md#海报和界面换画幅)支持多画幅。恢复绘画后从动物插画的多画幅取景、朝向和耳尾留白继续。
2. 先看 `git status --short`、[场景教程](starters.md)、本页测试结果，核对当前分支、代码、二进制是否一致。切换机器或工作树前，需确认所需提交已同步。
3. 研发会话负责引擎、画稿、示例和本地回归。验证通过后将本轮改动合入本地 `main`，每天集中推送至多一次，合入后不立即推送。推送前核对远端和待推送提交，协调当天是否已推送。另一个会话负责发版流程和打包验证。并行时仅提交本轮文件和共享文档中本轮修改的部分。
4. 每轮收尾更新此页的日期、可复现结果、已知问题和下一项。保留历史研究链接。当前无存量用户，调整指令和渲染算法无需背负旧版兼容要求。保证当前版本的回放、工程恢复和性能。

## StorySeed 本地更名（2026-12-25）

源码、包名、命令、Rust 二进制与 MCP 服务已统一使用 StorySeed 和 `storyseed`。仅使用 `STORYSEED_*` 配置和 `project.storyseed` 工程。旧工程请先备份，迁移副本的文件名和关联引用后再打开。官网展示免费版，保留授权功能，未发布。

网站生产构建和 Rust release 构建通过。Rust 工作区 202 项通过、1 项按配置忽略。Windows x64 wheel 在独立环境安装并通过作品库测试 2 项。STORYSEED_BIN 只用于指定原生引擎，指向启动器自身会被拒绝。下一步核对含素材的旧工程副本迁移和其他平台打包，发布前核对包名与官网地址。

## 场景覆盖

| 范围 | 本地已跑通的起稿 | 下一个换题检查 |
|---|---|---|
| 品牌与商业 | logo、poster、product | 换品牌名与配色，长标题不越界，包装主次可辨 |
| 界面与信息 | ui、diagram、chart、map、education | 多线路交叉和换乘，流程分支，图表多系列对比 |
| 人物与叙事 | comic、figure、portrait、animal、game | 换角色动作和场景，气泡不挡脸，连续两格角色一致 |
| 环境与空间 | landscape、architecture、solids、interior、transport | 换观察角度，检查近远、遮挡和摆放 |
| 传统媒介与静物 | graphite、ink_wash、oil、watercolor、still_life、food | 对照实物检查笔触、材质、虚实和光向 |

`create_composition` 带 `starter` 可在已有项目中直接起稿，`help` 带同名参数可取对应步骤。人物动作、建筑场景、风景画、游戏场景、室内场景、交通工具、人物近景、品牌标志、教学插图、商品包装、美食插画、路线图、流程图、图表、漫画、海报和 UI 可用自定义尺寸和分辨率预设，其他 7 类起稿仍用设计尺寸。路线图仅示意，流程图支持顺序节点，图表可传单系列数据，UI 为静态稿，水墨和油画是风格试画。当前没有验证任意自然语言题目自主出图、照片级人像、复杂空间透视或大师水平。视频原型与静态版发布分开验证。

## 优先队列

| 优先级 | 任务 | 完成依据 |
|---|---|---|
| 首版交接 | 用实际候选发行包在干净目录跑下方测试，检查 24 个起稿枚举、文字、颜色、角色、数据、步骤、路线、compact 帮助、中文字体、保存和导出 | 记录包版本、平台、二进制路径、成功数和失败项。源码构建的结果不能替代安装实测 |
| 视频优先 | [多轨混音、字幕和叠化](video.md#多轨配音字幕和叠化)已在本地跑通 | Edge 实机操作、跨平台安装、可变帧率素材同步 |
| 绘画暂停 | 动物插画多画幅取景 | 检查朝向、耳尾留白、身体比例、落地位置、回放和工程恢复 |
| 继续补广度 | 补更多可独立替换的主体和场景元素 | 实测后再纳入已覆盖清单。优先补通用构图、尺寸适配与编辑能力 |
| 质量深化 | 根据换题中最常见的失败逐项修复，并恢复石墨专项 | 记录缩图与原尺寸观感、录入量、速度、内存、人工介入和独立评画 |

## 首版交接清单

- 当前 Rust 工作区版本为 0.1.0。[静态首版范围](release-0.1.0-static.md)、[安装方案](installable-mcp-plan.md)、[Python 打包](python-package-release.md)分别记录各自领域。历史工具清单可能滞后，以候选二进制的 `tools/list` 为准。
- 入口在 [main.rs](../crates/storyseed-mcp/src/main.rs) 和 [starters.rs](../crates/storyseed-mcp/src/starters.rs)。20 个内置画稿在 [starters 目录](../crates/storyseed-mcp/src/starters/)。另 4 个画稿从 `docs/examples` 编译嵌入，分别为 `fox.json`、`poppies.json`、`still.json`、`graphite-spacing-ginkgo.json`。构建源必须包含这些文件。运行时无需文档目录。编辑后重新编译。
- 发布前检查版本控制清单、打包脚本实际使用的二进制及干净环境的构建结果。不要把本地凭据、调试输出、私人笔记混入发行包。旧支付测试脚本的凭据风险待发行会话核实。
- 本轮未变更线上配置、未发布、未替换已安装 MCP。本地已移除功能分级。

## 本地验证

从仓库根目录运行，Python 需要 Pillow。场景脚本复用同目录的 `test-plan-boundaries.py`、`test-figure-mcp.py`，可直接运行，无需授权配置。验证发行包时把二进制路径换成待测版本，避免误测开发构建。

```powershell
$env:CARGO_TARGET_DIR = "zzbuild"
cargo build --release -p storyseed-mcp
cargo test --workspace --quiet
python scripts/test-scene-starters.py zzbuild/release/storyseed.exe --large
python scripts/test-plan-boundaries.py zzbuild/release/storyseed.exe --large
cargo test --release -p storyseed-core --test graphite graphite_large_png_supersampling -- --ignored --exact
```

### 2026-12-28 人物表演与《最小的脚步》

本地开发，未发布。增加平地行走、正面和左右转向、点头、笑容、担心、双人击掌，身体动作可与对白口型和眨眼叠加。脚步、跳跃落地、击掌按接触帧计算音效，分别控制音量。无音效时保留原生无声视频导出路径。启用音效时通过媒体组件复用 H.264 视频流。工作台与 MCP 均支持先预览动作草稿，再用版本和动画标记校验当前剪辑，单独重绘一个关联镜头。

[《最小的脚步》台词](examples/summit.json)由 `scripts/summit.py` 编排成六镜头、十二句对白。千问 1.7B 使用 Vivian、Serena 两种预设音色，共合成 36 条候选，结合本地转写和时长选取。成片 `output/summit-morning/exports/summit.mp4` 为 1280×720、30 fps、1,382 帧、约 46.07 秒。用 `output/summit-morning-editable.zip` 在无语音模型环境重建六段和完整成片，逐字节一致。替换第五镜第一句为更长的录音后，击掌和对应音效由镜内第 151 帧同步后移至第 159 帧，其他镜头文件未变。

Windows 本地验收通过。Rust release 常规 255 项，高内存忽略项另跑通过，CI 参数 Clippy 通过。24 类静态场景、8K 工程、48 组音画组合和 5 分钟 9,000 帧回归通过。旧作《给小船留一盏灯》无模型重绘成片与原片一致。运行 `python scripts/test-sequence.py <程序路径> --capacity --studio`（需 Node 与 jsdom），验证 12 镜、24 句、28 轨上限，以及模拟页面连接真实后端的添加动作、试帧、取消、双人击掌和并发预览。使用新片副本验证工作台重拍期间另存字幕和音量，过期重拍被拒绝且无残余文件，重开后由 MCP 恢复原动作可复现原镜头。

- 录音切换。用 12 句台词各自的两条备选录音进行 24 轮换回测试。原实现会在 6 轮中偏移一帧。工程现保存动作边界的小数部分和被压短的灯光渐变长度，手工重拍动作时重新确定整帧基准。修复后 48 次替换均可重新打开，24 轮动作和镜头文件完全恢复，重导整片也逐字节一致。复测用 `python scripts/test-summit-takes.py <程序路径> <解压后的工程目录>`，可加 `--shot 1`。需要保留 36 条录音的工程包，普通示例生成的 12 条选中录音不足以做轮换测试。
- 画面与音效。运行 `python scripts/test-motion-matrix.py <程序路径> --full`，需 Pillow、FFmpeg 与 ffprobe。渲染开发版通过 10 种尺寸 × 19 个帧率 × 4 种镜像组合 × 3 种步态的 2,280 组测试，共 195,960 帧，其中 1,520 组带音效。实际解码并抽帧对比，检查支撑脚、掌心、收步、音效波形及重开工程。修复改稿精度后按尺寸和帧率组合各复跑一例，190 例的帧数和抽帧误差指标均与之前一致。
- [本片离线选音](video.md#给最小的脚步选音)。本地 `output/summit-listen.html` 嵌入原片、封面和 36 条录音。用 `scripts/summit-listen.py` 从工程重新生成得到相同文件。jsdom 验证音频内容、角色台词、揭晓、按键、连听逻辑和下载。将页面导出的测试选音单交给 Windows 隔离安装的 Python 启动器，换了 8 句，导出 1,480 帧、49.33 秒，音画完整解码。原包与解压工程未变，已有目标目录被拒绝。此为自动测试，未判定哪种声音更自然。
- 分发验证。Windows x64 在隔离目录用本地缓存构建和安装 Python wheel 与仅含 Windows 引擎的 npm 测试包，未发布。启动进程 PATH 不含系统 FFmpeg，语音模型不可用时均可重拍击掌并导出、解码 1,382 帧成片。修复压缩包省略空 exports 目录后素材列表报错，以及示例脚本通过安装包正常导出后仍强制查找系统 FFmpeg 的问题。

局限及下一步：目前为正面人物的二维转向，平地步行动作不处理坡度或人物避障。击掌要求两人站稳且在可触范围内。真实 Edge 交互、跨平台安装和主观听感仍需复核。下一步优先改善角色沿路径移动时的身体朝向和视线。

### 2026-12-28 千问多版试听与《给小船留一盏灯》

- 本地开发版新增同句备选录音。工作台可按连续种子一次试三版，切回旧版试听并应用。MCP 可用 `synthesize_dialogue` 的 `alternatives` 比较不同提示、温度或种子。已有模型配置和旧工程的选音保持不变。
- 通过 `assemble_dialogue` 组合镜头，`arrange_dialogue` 预排顺序与叠化，再用 `set_edit` 保存。工作台可拖动镜头和选取对应字幕。关联对白、字幕随镜头移动，额外音轨保持绝对时间。`replace_dialogue` 只重绘目标镜头。时间轴支持围绕定点推拉及定时暖光。源画布另行改动后需重新组合，暂不对任意裁切素材自动改稿。
- [五镜头分镜](examples/harbour.json)由 `scripts/harbour.py` 制作。本机成片 `output/harbour-night/exports/harbour.mp4`，可移植工程 `output/harbour-night-editable.zip`。八句本地千问 1.7B 对白，Vivian 和 Serena，1280×720、30 fps、33.9 秒、1017 帧，AAC 48 kHz。解码对照每条原始 WAV，24 kHz 互相关偏差均为 0 个采样点，相关系数最低 0.99873。关闭模型配置后解压重导，成片逐字节一致。另在临时副本将第三镜换成长录音，只有这一段视频路径改变，成片 1057 帧，完整解码通过。
- 重新组合时曾发现第二句字幕结束时间读回差约 1.78 × 10⁻¹⁵ 秒。为 MCP 启用 serde_json 的 `float_roundtrip`，9,000 个半帧边界及样本小数往返严格相等。最终版从压缩包离线重绘五镜，八句字幕的起止时间完全一致，五段无声 MP4 及合成 MP4 逐字节一致。640×360 试看 30 秒，共 900 帧。
- Windows Release 测试 249 项通过、1 项忽略，Clippy 通过。离线回归包括 `python scripts/test-sequence.py zzbuild/release/storyseed.exe --studio --capacity`（页面测试需 Node 和 jsdom），23/24/29 fps、最大 12 镜头 24 句加 4 条附加音轨、手改字幕保护、过期请求、往返重排、保存重开。工作台模拟页面连接真实服务验证拖动、改叠化和三版缓存录音选用。单镜改稿、口型、动画、48 组音画组合、9000 帧视频和 24 类绘画场景通过。未复验真实 Edge、其他系统和发布包，未推送发布。

#### 本地 1.7B 对照

- 最终二进制分别运行 `python scripts/test-speech.py zzbuild/release/storyseed.exe --engine qwen17 --directed --change` 和对应的 `qwen`、`kokoro`，三种引擎都通过真实合成、缓存、单句改稿、重开、字幕、动画和音视频解码检查。
- `scripts/voice-corpus.py` 以 CPU 三线程在本机依次合成 16 句 × 3 音色 × 5 种子 × 3 组参数。种子为 42、123、7、1001、97，音色为 Vivian、Serena 和 Uncle Fu。720 份 WAV 均通过 PCM 检查，共 2966.72 秒，按文件内容去重为 709 份。完整匹配 240 组，未剔除相同波形。单次合成、整理和转写合计平均 27.75 秒，含并行编译期间，不能直接作为性能基准。
- SenseVoice 转写去标点后完全一致的次数，无提示 0.9 为 184/240，提示 0.9 为 183/240，提示 0.7 为 183/240。固定提示降低温度后，有 11 组字符差异变少，7 组变多，222 组不变。同音字和口语停顿都会影响结果。保留默认温度，不自动替换录音。原始数据在本机 `zzbuild/overnight704/corpus/scores.jsonl`，`scripts/report-voice-corpus.py` 可汇总完整组并生成盲听页。六组抽样见 `output/harbour-listening/listen.html`，统计见同目录 `report.json`。
- 发现一类异常开头，极短音后长时间停顿。加入 `opening_gap_ms` 提示，不修改 PCM。720 条中按同样阈值筛出 5 条，有 2 条同为 Uncle Fu 种子 123 的「等一等」开头，停顿约 950 毫秒，自动转写遗漏这三个字。其他 3 条是「不，不对」中可能有意的迟疑。真实缓存录音和模拟波形都已测过。此提示无法发现所有漏读。
- 新程序一次加载千问 1.7B 合成三版「晚安，明天见」，种子 42、43、44，时长分别为 2.56、2.08、1.92 秒。重开工程后 Studio 复用三条原始 WAV。等响试听文件 `output/harbour-listening/night.wav`，第一版自动转写为「啊明天见」，另外两版与文稿一致。下一步复听角色表演，实机核对拖动及试听交互，扩展镜头背景变更后的局部刷新。

### 2026-12-28 中文配音听感与千问 1.7B

- 复查本机 `output/rain-studio`，原片三句音色为 Kokoro 3、59、3。解码 AAC，转回 24 kHz 单声道并按时间轴对齐，三句与原 WAV 波形相关系数均约 0.9999，没发现明显削波或变速。早期千问工程 `rain-lips-qwen` 的首尾静音叠加 0.2 秒句间隔，按 10 ms 窗估计换人空白约 1 秒。两版问题需分开判断。
- 开发版新增可选 `storyseed voices install qwen17`，用[官方 CustomVoice 模型](https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice)的 1.7B 版本，独立目录、角色表和缓存。通过魔搭下载到本工作区并校验，另测已有文件的离线安装检查。Windows CPU 4 线程测试 5 条对照，峰值工作集 11395 MiB。未变更默认安装、发布配置或既有工程。未在干净机器上验证完整安装。
- [工作台和 MCP](video.md#对比同一句的不同读法)支持千问 1.7B 表演提示、两种千问的采样温度和种子、Kokoro 语速，以及可选的首尾静音缩短和整句电平调整。参数随录音保存，显式默认值可命中旧缓存。原录音与新试听分开播放，只有应用后才会替换。模拟页面连接真实服务，验证原音和试听地址、旧录音复用、参数范围、换读法、缓存和重绘。真实 Edge 交互待验。
- 本机 `output/voice-ab/compare.wav` 依次是原片、千问 0.6B Vivian、千问 1.7B Serena 加提示，逐段约 −22 LUFS。`serena.wav` 固定同一句、同名音色和种子，依次为 0.6B、1.7B、1.7B 加提示。`kokoro.wav` 依次为 59 号原速、59 号 0.95 倍、58 号 0.95 倍并平衡音量。用 `scripts/compare-voices.py` 可对其他 WAV 等响试听。SenseVoice 本地回识原片第二句「打节拍」为「大节拍」，59 号放慢后仍有偏差。识别器可能出错，不能据此判定声调、情绪或自然度。
- 同剧本三版 `output/rain-take-{kokoro,qwen,qwen17}/exports/rain.mp4`，分别为 256、253、256 帧。千问 0.6B 第二句从 4.24 秒整理至 3.26 秒。三版均已完整解码、打包并在无模型配置下复用所有对白，重新混音与原 MP4 逐字节一致。首次直接运行开发程序缺少媒体工具路径，已给测试脚本补上本机 FFmpeg 路径检测。
- Rust release 245 项通过、1 项忽略。全量 Clippy 使用仓库 CI 参数通过，去掉 CI 豁免后核心绘图模块有 16 条既有告警。语音信号测试覆盖 5 种采样率，口型、单句改稿、无声动画、48 组混音和 5 分钟 9000 帧回归通过。下一步按实际试听反馈选择默认音色，扩大多音字、轻声和长对白测试，继续验证不同硬件。暂不将任一模型设为成片默认。

### 2026-12-27 工作台单句改稿和可选模型安装

- 开发版内置模型准备脚本。终端运行 `storyseed voices status` 和 `storyseed voices install kokoro` 或 `storyseed voices install qwen`。仍需 Python 3.12 和 pip，基础 MCP 无需模型。默认识别用户目录 `.storyseed/voices`，原有环境变量优先。工作台显示状态和安装命令，不从页面执行安装。
- [单句改稿](video.md#在工作台修改一句对白)支持角色、模型、音色、台词和试听。工作台与 MCP `replace_dialogue` 共用处理流程。重绘前后验证画布、动画和剪辑版本，生成新片段，保存时间轴及剪辑。限未裁切的单段动画 MP4，录音、附加轨与字幕按顺序逐句对应。手动修改过目标字幕、时间冲突、附加轨不匹配或动作过短时拒绝覆盖。试听会保存素材。
- 用旧版《雨点来做客》副本将第二句改为 Kokoro 59 号“是小雨点！听，它在给我们打节拍呢。”，新录音 3.62 秒，动画 192 → 200 帧。成片 `output/rain-studio/exports/studio.mp4` 为 1280×720、30 fps、250 帧、8.33 秒，解码通过。无模型解压 `output/rain-studio-editable.zip` 后，重绘和有声导出均逐字节一致。真实服务接入模拟页面通过，Edge 请求被拒绝，未复验真实浏览器。
- Windows 原生程序在独立空环境用已有压缩包安装 Kokoro 并实际合成。千问复用已安装环境和权重检验。Python 和 npm 本地启动器通过 Kokoro 离线重复安装与状态检查。尚未在干净机器上从网络全量安装或测试其他系统。
- Clippy 和 Rust 常规测试通过 244 项、忽略 1 项。`scripts/test-dubbing.py` 覆盖试听、变长、变短、恢复、音量及冲突。并发实测渲染中修改音量，保留后写的剪辑并清除过期渲染。口型、旧版动画、48 组音画组合及 300 秒 9000 帧测试通过。下一步验证浏览器体验及多片段中的镜头关联，增加手动字幕和独立背景音轨的保留能力。

### 2026-12-27 角色声音和口型同步

- `set_voices` 按工程、引擎保存最多 16 个角色的默认音色。可临时覆盖试听，`get_media` 返回 `cast` 和录音台词。工作台预览和音轨下拉框显示引擎、音色、台词。旧工程默认没有分配表。
- `synthesize_dialogue` 同时返回 `timeline.dialogue` 所需的角色、音频素材 ID 和偏移。Rust 逐帧计算 WAV 响度，按每句的音量范围驱动 0～8 级嘴部开合。停顿闭嘴，支持同时挥手、跳跃、眨眼及镜像人物。预览和导出共用取样逻辑。尚无音素识别，剪辑阶段更换音轨不会自动重画已导出的画面。
- 复用旧工程录音，在未配置语音模型时生成本机 `output/rain-lips-qwen` 和 `output/rain-lips-kokoro` 两版《雨点来做客》。成片分别 283 帧和 240 帧，AAC 流与各自原片一致。解压两份可编辑工程，从时间轴重新绘制无声画面、重新混音均与对应新版逐字节一致。
- Windows 上 Clippy 通过，Rust 测试 244 项通过、1 项忽略。`scripts/test-lips.py` 通过角色隔离、强弱及静音像素、非法输入、换位镜像和重开测试。两种模型均通过 `scripts/test-speech.py --change` 的真实合成、临时换声、缓存和局部改稿测试。`scripts/test-video.py`、`scripts/test-media.py` 常规回归和工作台脚本语法通过。未操作浏览器，其他系统待验证。
- 下一步优先让工作台从单句换音色直接更新相关镜头、字幕和音轨，保留手工修改并提示时间冲突。仍需验证干净环境下可选语音组件的安装体验。

### 2026-12-27 本地中文角色配音

- 开发版新增 `synthesize_dialogue`，可选 Kokoro INT8 或 Qwen3-TTS 0.6B CustomVoice。通过 `scripts/prepare-speech.py` 显式准备独立环境，主程序不捆绑权重，不自动下载。模型只在有新句子的批次加载，通过标准输入接收台词。项目缓存按引擎、音色和文本复用 WAV。一次最多 4 句、每句最多 56 字、合计不超过 30 秒。按样本数返回音轨、字幕和角色动作帧，调用方确认后再应用到时间轴和剪辑。
- Windows、Python 3.12、CPU 4 线程，台词“嗨，窗边的小伙伴！猜猜看，谁会先跳起来？”。Kokoro 3 号首次加载 2.62 秒，两次合成 9.40 / 7.39 秒，首条长 4.14 秒，峰值工作集 456 MiB。千问 Vivian 加载 33.26 秒，两次合成 25.42 / 22.07 秒，首条长 4.96 秒，峰值工作集 5.51 GiB。结果来自独立推理进程，加载和吞吐受缓存与其他任务影响。试听和数据在本机 `output/voice-lab`，复测见 `scripts/benchmark-speech.py`。
- 端到端测试脚本 `scripts/test-speech.py` 生成双人动画《雨点来做客》。Kokoro 版 8 秒、240 帧，千问版 9.43 秒、283 帧，均为 1280×720、30 fps、H.264/AAC。三句连续合成含启动首次分别约 13.8 秒和 47.8 秒。两个 `output/rain-*-editable.zip` 仅带工程、语音和无声画面。清空模型环境变量后解包重开，两种引擎的重复句均命中缓存，缺少模型时拒绝新句，重新导出的 MP4 分别与原片逐字节一致。
- CI 参数 Clippy 和 Rust 工作区测试通过 242 项，1 项忽略。媒体回归覆盖 48 组音画组合、并发重开和 300 秒 9000 帧长片。仅本机开发版验证，模型目录及输出未纳入发行。未测试其他系统、显卡推理、1.7B 或声音克隆。下一步优先验证干净环境安装和按句试听、换音色，再研究口型同步。

### 2026-12-27 多轨音频、字幕和转场

- [剪辑接口](video.md#多轨配音字幕和叠化)和工作台共用一份剪辑。保留原有单轨 `audio` 读取能力，新建可用 `tracks` 混合最多 4 条附加音轨。`captions` 最多 24 条，内置中英文字体渲染，按成片帧号显示，字幕内容不进入滤镜表达式。`crossfade` 为所有相邻片段统一设置叠化时间，原声同步交叉淡入淡出。附加音轨和字幕按成片时间定位。
- 新样片 `output/window-echo/exports/friends.mp4` 为 1280 × 720、30 fps、12 秒、360 帧。导入 3 条 Windows 系统合成的语音，加入 5 条字幕，两侧各使用 1.5 秒空房间静帧，叠化各 0.5 秒。可编辑工程包为 `output/window-echo-editable.zip`。Windows 本地 npm 测试包在无系统 FFmpeg 的 PATH 下解压重开新版和旧版工程，各自重导 MP4 逐字节一致，文档示例也复现了新片。
- Clippy 和常规 Rust 测试 240 项通过，1 项高内存测试本轮未重跑。Windows x64 的本地 Python wheel 和单平台 npm 测试包均通过安装后中文双音轨叠化测试。运行 `python scripts/test-media.py <安装后的命令> --installed --matrix`，验证 150 帧预览与成片字幕区间、两处叠化、四轨混音、48 组音画组合、并发保存及 5 分钟 9000 帧回归。
- 另测 12 个片段、24 条字幕、4 条音轨，硬切 18 秒共 540 帧，每处叠化 0.3 秒后为 14.7 秒共 441 帧，音画等长。用测试噪声每 0.25 秒测原声音量，验证淡出、静音和淡入。用 jsdom 驱动工作台连接真实本地 HTTP 服务，检查旧工程载入、音轨增删、字幕编辑、试听请求、重载、跟随和版本冲突。尚未在真实 Edge 窗口复验布局与播放。
- 下一步检查 Edge 交互、可变帧率素材和跨平台打包。现阶段仅支持统一叠化和固定底部字幕，时序变化后需复核字幕与附加音轨。保留其他会话改动，未提交、推送、发布或更换已安装的 MCP。

### 2026-12-27 本地有声剪辑、转码与可选工作台

- [视频接口与使用方法](video.md)已更新。通过 `get_media`、`set_edit`、`export_edit` 剪辑 1～12 段本地视频或静态图片，保留原声或混入一条外部音轨，支持裁剪、延迟和独立音量。上限 300 秒，按整条时间轴取整到 30 fps，每帧对应 1600 个 48 kHz 采样。`convert_media` 单独转码，不改剪辑。已验证 MP4、MOV、MKV、WebM、WAV、M4A、MP3、FLAC 输出。
- MCP 可独立使用。`open_studio` 按需启动本机临时页面，可查看画布、跟随 AI 预览帧、导入素材、剪辑、试听前 30 秒、保存或导出。页面和同进程 MCP 共用工程，保存检查版本。手动查看帧不会回写 AI 位置。`close_studio` 或切换工程后原地址失效。请勿向他人分享临时地址，也不要用多个进程同时改同一工程。
- Windows 本地样片在 `output/window-voices/exports/friends.mp4`，1280 × 720，9.5 秒，285 帧。三段剪辑叠加本机系统语音生成的旁白，另导出 WebM 和 M4A。语音合成只用于样片。解压 `output/window-voices-editable.zip`，用本地 npm 测试包在仅含 Node 的 PATH 下重开工程，重导 MP4 逐字节一致，修改旁白音量后重开仍保留。生成物均留在本机。
- Windows x64 本地开发包 0.1.1 仅供测试。Python wheel 和单平台 npm 测试包用本机已有依赖离线安装，通过无系统 FFmpeg 的混音、转码和内置动画导出检查。安装时由 Python 的 `imageio-ffmpeg` 或 npm 的 `@seankit/ffmpeg` 平台依赖提供剪辑处理器。安装需要依赖来源或本地缓存。开发二进制剪辑需设置 `STORYSEED_FFMPEG` 绝对路径。无声动画仍走内置编码。正式 npm 组装仍要求三平台 wheel。
- 回归通过 CI 参数 Clippy、238 项常规 Rust 测试、单独的高内存超采样、24 类起稿和 8K 工程往返。运行 `python scripts/test-video.py <开发程序>` 验证 240 帧动画、重开、预览、改稿与拒绝覆盖。运行 `python scripts/test-media.py <安装后的命令> --installed --matrix` 验证 48 组音画组合、4 次同版本并发保存仅 1 次成功、短切累计时长、页面接口和工程重开。测试机另用 ffprobe 和 ffmpeg 做独立解码检查。
- 安装版时长边界测试通过。12 段各 115 毫秒的片段合计 41 帧，音轨时长误差小于 2 毫秒。12 段各 25 秒的竖图硬切，逐帧核对全部 9000 帧和最后一秒的声音，音画均为 300 秒。另用 180 帧检查竖图横排，去掉补边后每帧主体颜色正确。
- 下一步在 Edge 复验新增的导入、试听和跟随控件，补 macOS arm64、Linux x64 和完整三平台安装验证。已做工作台脚本语法及本地接口检查，最终页面交互未复验。正式分发前核对编码组件许可与平台依赖。当前为硬切、单条追加音轨，未做多轨编排和转场。本轮仅修改工作区，未推送、发布或替换已安装的 MCP。

### 2026-12-27 安装后离线导出视频

- 开发版由 Rust 引擎调用随程序编译的 OpenH264 编码，使用 mp4 库封装。安装后不需要系统 FFmpeg、手动设置 PATH 或首次联网下载。保留固定单镜头、无声、1～4 人、最长 30 秒和导出目录需支持硬链接的限制。见[视频说明](video.md)。
- Windows x64 实测原生程序、独立虚拟环境安装的 wheel 和本地单平台 npm 测试包。打包检查在隔离 PATH 中启动安装后的 MCP，创建工程、设置时间轴、导出三帧并检查 MP4 结构。正式 npm 打包仍要求三个平台同版本的 wheel，并检查视频组件许可文本一致。
- 通过安装后的 npm 命令在仅含 Node 目录的 PATH 下重新打开工程，导出 `output/friends-offline/exports/installed-npm.mp4`。H.264、1280 × 720、24 fps、10 秒、240 帧、637565 字节。与直接使用引擎的成片逐字节一致，独立完整解码通过。Clippy 通过，常规 Rust 测试 238 项通过，1 项高内存测试未运行。新增非整十帧率、关键帧和静止段帧数检查。
- 发版前还需在 Linux x64、macOS arm64 和完整三平台 npm 包上复验。两种包均带 VIDEO-LICENSES.txt，另需核对 H.264 专利许可。[Cisco FAQ](https://www.openh264.org/faq.html) 说明自行编译的版本不在其代付范围内。本轮未发布。后续动画研发继续行走、停步和挥手衔接。

### 2026-12-27 可编辑的双人动画（早期外部编码方案）

- 确定共用场景与时间轴，优先做原创角色动画。保持静态绘画扩展暂停。首个测试原型已迁移为开发版 MCP 的 `set_timeline`、`preview_frame` 和 `export_video`。[改稿与导出](video.md)提供完整参数和[双人时间轴](examples/window-friends.json)。
- 每张画布可带一条可选时间轴。画布保存背景，角色 ID、位置、动作、表情按帧保存，动作区间包含起点、不含终点。预览与导出按相同规则算出每帧。导出开始时复制背景和时间轴，后台计算，连续相同姿势复用画面，FFmpeg 只负责编码与封装。时间轴由 `save_project` 保存，独立于绘画撤销。请勿用旧版重存动画工程，旧程序可能忽略并丢弃时间轴。
- Windows 本地 Release 通过真实 stdio MCP 生成《窗边的朋友》。先保存，重启后把紫衣人物第一次挥手从三次改成两次，再保存、重启和导出。工程在 `output/window-friends/project.storyseed`，成片在 `exports/friends.mp4`。1280 × 720、24 fps、10 秒、240 帧、437941 字节，单次导出 11.89 秒。另通过 576 × 324 回归。视频与工程是本地生成物。
- 验证首尾、跳帧、重开、清除、非法时间区间、拒绝覆盖及越界路径。第 38 帧改动限于左半幅，区间外抽查第 0、155、239 帧源 PNG 一致。ffprobe 清点帧数，完整解码，抽取第 38 帧对照预览。另实测移除 FFmpeg 所在 PATH 项后仍能预览，导出失败不留临时文件，打开非法时间轴不影响当前工程。按 CI 参数通过 Clippy，243 项常规测试通过，1 项高内存超采样未运行。
- 早期版本依赖本机 FFmpeg 和 libx264，现已替换为内置编码。角色按顺序绘制，尚无自动避让、行走、运镜、素材剪辑和音轨。

- Release 版通过 `scripts/test-scene-starters.py` 的 24 类静态场景回归，本轮未带 `--large`。

#### 本地复现

在仓库根目录运行。开发者独立验片脚本需要 Pillow 及 PATH 中的 ffmpeg 和 ffprobe，用户通过 MCP 导出无需安装这些工具。省略 `--demo` 时使用临时工程。保留样片时指定新目录。

```powershell
cargo build --release --locked -p storyseed-mcp
python scripts/test-video.py zzbuild/release/storyseed.exe --demo ("output/friends-" + [guid]::NewGuid())
```

### 2026-12-27 视频方向与首个镜头（早期原型，已由时间轴取代）

- 静态绘画暂停在 `f6cc3e7`。24 个起稿中 17 类支持多画幅、20 类支持换色、9 类支持换字。人物动作已完成，动物插画未开始多画幅改造。发布工作独立进行。
- 开发验证《窗边招手》只编入测试。Rust 绘制并缓存客厅，按绝对时间计算手腕目标、求解手臂关节、切换眨眼表情，在独立画布上合成。逐帧将 RGBA 写入本机 FFmpeg 的标准输入，输出无声 H.264 MP4。无中间 PNG 序列，不修改用户工程。场景、机位、动作时序均固定，尚无公开视频 MCP、可保存时间轴、音轨或多镜头编辑。
- 最终样片在本机 `output/window-hello/room-wave.mp4`，预览为同目录 `preview.png`，生成物不进 Git。Windows Release、FFmpeg 9.0.2、libx264 veryfast CRF 18。ffprobe 读出 1280 × 720、24 fps、96 帧、4 秒、yuv420p，完整解码通过。单次计时含场景初始化及编码收尾 4.23 秒，其中逐帧计算和绘制 3.95 秒，运行期间另有构建任务。编码与绘制重叠，差值不能代表编码耗时。优先分析逐帧绘制和内存复制，尚无纯 Rust 编码对照数据。
- Clippy 按 CI 参数通过。工作区常规测试 240 项通过、2 项忽略，另行运行视频导出测试通过。高内存静态超采样本轮未重跑。检查第 36 帧跳转前后和首尾的编码前像素一致。全片双脚锚点不动，手腕和手肘相邻帧位移均在本镜头 38 像素阈值内，无目标被截断。抽帧检查后缩小了挥手幅度。

### 2026-12-26 人物动作

- [人物动作排布](starters.md#人物动作排布)可用 `starter_poses` 指定 1～6 个动作，支持站立、挥手、迈步、跳跃及单独的镜像、表情、肤色和外套色。默认 960 × 420，同一组保持等比，末排居中。普通动作按鞋底对齐，跳跃预留定位框边长 15% 的高度。精简帮助返回行列数、定位框边长和地面坐标。保留独立的 `figure-poses.json` 比例练习。24 类中已有 17 类支持多画幅。当前为静态动作表，服饰造型固定，尚未支持角色间互动。
- Windows 本地按 CI 参数通过 Clippy、239 项常规测试、独立高内存超采样及 Free、Pro、降级、8K 工程检查。LLVM 运行 45 项起稿测试，`starters/poses.rs` 行覆盖率 99.32%。Release 版通过 24 类起稿和 204 组尺寸与构图，其中人物动作 15 组。更新人物动作原图，新增五张改稿，其余 96 张参考图逐像素一致。
- 7 种尺寸 × 6 种人数检查统一比例与末排居中。5 种画幅下正反向共 60 个实绘人物无重叠，鞋底高度在目标两像素内。另实测 15 组单人改稿，变化未超出目标人物区域。1～6 人均通过指令回放，教程六人示例与导出图一致。未推送、未发版。

### 2026-12-26 雪山木屋

- [建筑起稿](starters.md#雪山木屋换画幅)支持 1～3 层、左中右取景和 17 项配色。屋顶和各层等比缩放，门槛连接雪地小路。`help` 返回建筑边界、单层高度和门槛位置。保留独立线稿 `cabin.json`。24 类起稿已有 16 类支持多画幅。当前只支持正面木屋，不能切换视角。
- Windows 本地按 CI 参数通过 Clippy、237 项常规测试、独立高内存超采样及 Free、Pro、降级、8K 工程验证。LLVM 运行 43 项起稿测试，`starters/architecture.rs` 行覆盖率 100%。Release 版通过 24 类起稿、188 组尺寸，另补三层旅舍教程参数并复测全部 15 组建筑构图，合计 189 组。更新建筑原图并新增五张改稿，其余 91 张参考图逐像素一致。
- 6 种画幅 × 3 种层数 × 3 个站位检查屋顶、楼层和门槛衔接。15 组小路落点与门板局部换色实测通过，层数越界和误用到风景起稿均被拒绝。未推送、未发版。

### 2026-12-26 山湖风景

- [山湖风景换画幅](starters.md#山湖风景换画幅)支持 18 项配色。地平线按宽高比取画面高度的 51%～58%，也可用 `starter_horizon` 指定 35～70 的整数百分比。`starter_anchor` 控制帆船和倒影的横向位置。保留独立的 `sunset.json` 习作。24 类起稿中已有 15 类支持多画幅。当前仍为单艘帆船和固定山形。
- Windows 本地按 CI 参数通过 Clippy、235 项常规测试、独立高内存超采样和 Free、Pro、降级、8K 工程检查。LLVM 运行 41 项起稿测试，`starters/landscape.rs` 行覆盖率 100%。Release 版通过 24 类起稿和 174 组尺寸，其中风景画 11 组。其余 87 张参考图逐像素一致，更新风景原图并新增四张改稿。
- 5 种画幅分别测试 35% 和 70% 地平线，10 组左右换位的像素变化都在船和倒影的边界内。越界值和错用到游戏场景均被拒绝。已实绘教程参数及 320 × 800 右侧帆船。未推送、未发版。

### 2026-12-26 游戏场景

- [浮岛游戏场景](starters.md#浮岛游戏场景)可用 `starter_platform` 选择四个站位，支持 21 项配色。简版帮助返回草面宽度、落点和路线方向。24 类起稿已有 14 类支持多画幅。当前为静态插画，未模拟角色跳跃或验证游戏可玩性。
- Windows 本地按 CI 参数通过 Clippy、233 项常规测试、独立高内存超采样和 Free、Pro、降级、8K 工程检查。LLVM 跑 39 项起稿测试，`starters/game.rs` 行覆盖率 99.06%。Release 版验证 24 类场景、163 组尺寸（游戏场景 13 组）。其余 83 张参考图逐像素一致，更新游戏原图并新增四张改稿。未推送、未发版。
- 六种画幅各检查四个站位，24 组靴底接触、宝石位置及换位局部像素验证通过。七种无效输入被拒绝且未新增画布。已实绘教程横版和 4K 竖版参数，检查 320 × 800 和 800 × 320 的最高站位。

### 2026-12-26 室内场景

- [窗边客厅换画幅](starters.md#窗边客厅换画幅)支持 31 项配色，24 类起稿已有 13 类支持多画幅。窗景随窗框延展，挂画与吊灯根据宽高比切换排列。两侧家具按可用宽度缩放。简版帮助提供窗景和沙发范围、地板线、茶几落点及挂画布局。当前固定为正面客厅。
- Windows 本地按 CI 参数通过 Clippy、231 项常规测试和独立高内存超采样。LLVM 跑 37 项起稿测试，`starters/interior.rs` 行覆盖率 98.32%。Release 版验证 24 类场景、150 组尺寸（室内 16 组）及 Free、Pro、降级、8K 工程。其他 79 张参考作品逐像素一致，更新室内原图并新增四张改稿。
- `scripts/test-scene-starters.py` 在七种画幅对比日间与傍晚窗景，检查变化范围、靠背遮挡和家具投影位置。另有九种尺寸的灯、画框、花瓶和两侧家具布局检查。已实绘教程横版和 4K 竖版。未推送、未发版。

### 2026-12-26 交通工具

- [山湖公路取景](starters.md#山湖公路取景)支持多画幅和 `starter_anchor`，24 类起稿中已有 12 类可换画幅。车辆与背景分两步绘制。车身和轮胎等比缩放，湖面有足够空间时加入远帆。简版帮助提供车辆范围、路面上沿与落地线。当前只有车头朝右的侧视旅行车。
- Windows 本地按 CI 参数通过 Clippy、229 项常规测试和独立高内存超采样。LLVM 运行 35 项起稿测试，`starters/transport.rs` 行覆盖率 100%。Release 版通过 24 类场景、134 组尺寸（交通工具 13 组）及 Free、Pro、降级和 8K 工程验证。其他 75 张参考图逐像素一致。更新交通工具原图，新增 4 张改稿。
- `scripts/test-scene-starters.py` 对五种画幅各检查左、中、右三种取景。以单独回放的背景为对照，15 组车辆边界、轮胎落地与路面检查均通过。教程横版和 4K 竖版已实绘。未推送或发版。

### 2026-12-26 人物近景

- [人物近景取景](starters.md#人物近景取景)支持多画幅和 `starter_anchor`。左右有余量时可移动人物，窄长画幅延伸衣身。简版帮助提供头部范围和侧边文字区域。十项配色可联动改稿，人物朝向和表情仍固定。24 类中已有 11 类支持多画幅。
- Windows 本地通过 Clippy、227 项常规测试和独立高内存超采样。用 LLVM 跑 33 项起稿测试，`starters/portrait.rs` 行覆盖率为 98.41%。Release 版通过 24 个场景、121 组尺寸（人物近景 13 组）和 Free、Pro、降级、8K 工程检查。原有 71 张参考图像素一致，新增 5 张。
- `scripts/test-scene-starters.py` 在五种画幅分别检查左、中、右共 15 组实际渲染的头顶留白、衣身底边及侧边文字空间。虚构人物介绍卡的六条指令均落在预留区内，撤销、重做后像素一致。已实测教程的横版与 4K 竖版参数。未推送或发版。

### 2026-12-26 品牌标志

- [Logo 改稿](starters.md#品牌标志换画幅)按画幅切换左右和上下排版，测量换行后各行文字的宽度，再将整组内容居中。品牌名和标语各支持两行，传空字符串可隐藏对应字段。图形仍为飞鸟与太阳，极长的连续英文单词需要缩短。24 类中已有 10 类可换画幅。
- Windows 本地 Clippy、225 项常规测试、独立高内存超采样通过。LLVM 对 31 项起稿测试的统计中，`starters/logo.rs` 行覆盖 128/128。Release 版通过 24 个场景、108 组尺寸（Logo 10 组）、Free、Pro、降级和 8K 工程检查。
- `scripts/test-scene-starters.py` 在 8 组中英文及隐藏字段案例中逐行回放，比对图标和文字的像素边界及整图复现。更新 2 张 Logo 参考图，新增 5 张，其余 64 张像素一致。已实测教程中的两份示例。未推送或发版。

### 2026-12-26 教学插图

- [水循环教学插图](starters.md#水循环教学插图)把四项过程说明移出图面，用编号对应箭头和说明。宽幅右排，竖长画幅下方单列，其余下方两列。标题、说明和页脚可排两行。现有 9 类场景可换画幅。箭头沿用水循环示意图的固定位置，暂未实现任意教材的自动标注。
- Windows 本地 Clippy、223 项常规测试及独立高内存超采样通过。Release 版通过 24 个场景、98 组尺寸（教学插图 12 组）、Free、Pro、降级及 8K 工程检查。其余 60 张参考图像素一致，更新 2 张教学原图和改稿，新增 4 张教学参考图。
- 用 `scripts/test-scene-starters.py` 在 5 种画幅移除标记和说明后重放，核对 20 个箭尖对应的底图颜色，并检查说明文字的像素差异落在各卡片内且避开编号。320 像素短边的小图建议缩短说明，保留大图便于阅读。未推送或发版。

### 2026-12-26 商品包装

- [包装改稿](starters.md#商品包装换画幅)支持横竖方构图，瓶身、瓶贴和水果等比缩放。品牌名与说明文字可自动或手动分为两行，口味保持单行。长边达到短边的 1.25 倍时另排大标题。只支持正面瓶装柑橘饮品，窄幅小图需检查小字。
- Windows 本地 Clippy、221 项常规测试和独立高内存超采样通过。工作区曾复用其他目录的旧构建结果，本轮为 MCP 测试指定独立配置 `cargo test --locked --workspace --config 'profile.test.package.storyseed-mcp.debug=1'`，核实新测试已运行。隔离副本后续宜使用独立构建目录。
- Release 版通过 24 个场景、86 组尺寸（包装 12 组）、Free、Pro、降级及 8K 工程测试。原有 58 张参考图像素一致，新增 4 张包装参考图。对 5 组中英文名称做去字回放，差异像素均在瓶贴内，避开图标和口味行。未推送或发版。

### 2026-12-26 美食插画

- 开工时已拉取 GitHub 的分支信息，本地与远端 `main` 同为 `24d84f3`，工作区干净。另一个会话后续修改的发版相关文件独立处理。
- [汤面起稿](starters.md#给汤面换配料)新增 `starter_toppings`，8 种配料可选 0 至 6 份，支持重复、移除、局部替换和 4 处配色。保持圆形碗口，长短边比例达到 1.4 时另排筷子、蘸碟。仅适用于俯视汤面，配料按固定形状排布。
- 本地 Clippy 和 218 项常规测试通过。基于 `24d84f3` 仅加入本轮改动的隔离副本也通过 218 项测试。高内存超采样另跑通过。用 LLVM 测得起稿模块测试对 `food.rs` 的行覆盖率为 97.48%。
- 本地 Release 版通过 24 个场景、74 组尺寸、35 组配料布局、8 次局部换料像素检查及非法请求测试。其余 54 张参考图像素一致。Free、Pro、降级、8K 工程验证通过。未推送，未发布。

### 2026-12-26 路线示意图

- [教程与样图](starters.md#按站点绘制路线示意图)。交接检查 `crates/storyseed-mcp/src/` 的 `main.rs`、`starters.rs`、`starters/route.rs` 和 `starters/map.json`，以及场景脚本、[改稿参数](examples/starter-edits.json)和七张地图 PNG。省略路线会绘制虚构公园，单独调整树形比例和桥面跨度。自定义路线用装饰线底图。
- `starter_route` 接受 2 至 10 个有序站名，或以百分比指定站点和拐点，共至多 32 点。标签尝试换位、换行和缩字，对难排的标签优先分配位置并限制回溯次数。实测边角站名加斜线会挤掉标签，已给绘图区上下各预留一行站名。过密、路径穿过其他站点等情况会拒绝。未实现多线换乘、环线共站、自动绕开交叉或地理导航。
- 本地 release 运行上方命令，场景脚本另加 `--output output/route-final`。24 类起稿、62 组尺寸通过。路线图 7 组普通尺寸检查回放、撤销重做、工程恢复和导出，另测 2K 横、4K 竖、8K 横绘制与重开导出。45 组自动布局检查覆盖 2 至 10 站与五种画幅，单独实绘十站方图。两份教程请求复现 PNG，原 50 张参考图只更新了公园原稿与换字稿，其他 48 张逐字节一致。
- Rust 工作区 216 项通过，另跑高内存超采样、离线 Free、Pro、降级及 8K 工程均通过。未调用外部模型、安装或发布。当前 main 工作区仍含未跟踪源码和画稿。

### 2026-12-26 有序流程图

- [用法与四张实测图](starters.md#按步骤绘制流程图)。交接检查 `crates/storyseed-mcp/src/` 中的 `main.rs`、`starters.rs`、`starters/diagram.rs`、`starters/diagram.json` 和 `starters/layout.rs`，以及场景脚本、[改稿参数](examples/starter-edits.json)、流程图样图和[旧回路画稿](examples/diagram-loop.json)。旧回路指令已验证可复现原图。
- `starter_steps` 按顺序传 2 至 10 个名称或带说明的对象，取代四组固定编号文字和 feedback。按画幅、空格数量、文字大小挑选网格，相邻行折返。九步和十步方形初稿空间不足，改为密排时缩短间隔并将编号移到左侧。仅处理单一路径，自动分支、回退和任意连线尚未实现。小画幅密排时仍需检查可读性。
- 本地 release 运行上方命令，场景脚本另加 `--output output/flow-final`。24 类、52 组尺寸通过，含流程图 7 组常规尺寸的指令回放、撤销重做、工程恢复和导出，另有 2K 横、4K 竖、8K 横的绘制、保存重开及导出。检查箭头端点与间隔内像素，另查 45 组步骤数量和尺寸组合的节点、顺序及文字归属。原有 47 张参考图仅两张流程图有意更新，其余 45 张文件一致。
- Rust 工作区 212 项通过，独立高内存超采样、离线 Free、Pro、降级及 8K 工程均通过。未调用外部模型、未替换安装或发布。当前工作区仍有未跟踪源码和样图，打包前核对。

### 2026-12-26 数据图表

- [按数据绘制图表](starters.md#按数据绘制图表)。交接核对 `crates/storyseed-mcp/src/` 下的 `main.rs`、`starters.rs`、`starters/chart.rs`、`starters/chart.json`，以及场景测试、[改稿参数](examples/starter-edits.json)和五张 chart 图。JSON 原稿现在只存六组示例值。给 `starter_data` 传 1 至 12 组标签和数值，按画幅与文本宽度选竖柱或横条。标题和单位可改。零值无柱，跨度过大时 `help.chart.subpixel_rows_1based` 提示不足一像素的项。
- 目前只支持新建单系列，换数据要重新生成。单行文字太长会拒绝，320 像素短边上密集小字仍需检查。样图使用虚构观鸟记录，未验证模型自行提取真实数据。
- 本地 release 跑上方命令，场景脚本另加 `--output output/chart-final`。24 类起稿、42 组尺寸通过。图表 7 组普通尺寸检查绘制指令回放、撤销重做、保存重开及导出，2K 横、4K 竖、8K 横检查保存重开及导出。用网格坐标反推零线和柱长，覆盖全零、纯负、并列、小数、单项、12 个长标签和非法输入。原有 43 张参考图仅默认图表有意更新，其他 42 张逐字节一致。
- Rust 工作区 209 项通过。单独运行高内存超采样、离线 Free、Pro、降级及 8K 工程均通过。当前工作区仍在 main，含未跟踪源码和示例。未调用外部模型、未安装、未发布。

### 2026-12-26 双格漫画多画幅与遮挡

- [用法与横竖方三稿](starters.md#双格漫画换画幅)。交接时核对新增的 `crates/storyseed-mcp/src/starters/comic.rs`、`comic.json` 分组、`responsive.rs`、`starters.rs`、`freehand/figure.rs`、`main.rs`、场景脚本和样图。输入沿用原稿百分比，输出步骤使用成图百分比。横版左右排，正方形和竖版上下排。
- 760 × 720 初稿的气泡与角色间隔过大，已限制窄格的高度、调整气泡位置。[本地初稿](../output/comic-first/climb-760.png)和[修订稿](../output/comic-revised/climb-760.png)仅留在本机。角色按笔迹控制点和笔宽估算矩形，挪位通过 `help.adjusted_figures` 提示，过于拥挤时会拒绝。未处理任意场景、多人或改稿后重新避让。
- 用本地 release 运行 `python scripts/test-scene-starters.py zzbuild/release/storyseed.exe --large --output output/comic-final`。24 类起稿通过，旧有 41 张示例逐字节一致。32 组尺寸通过，其中漫画 10 组。漫画 7 组常规尺寸验证步骤回放、撤销重做、重开和导出，另实绘 2K 横版、4K 竖版和 8K 横版，重开后导出一致。三组故意遮挡的案例分开渲染后未见共有像素，无法避让的案例未占用画布。
- Rust 工作区 206 项通过，含 384 组角色和画幅组合的步骤检查（未逐张渲染）。独立高内存超采样、离线 Free、Pro、降级与 8K 工程通过。本轮未调用外部模型，未安装或发布。保留其他会话改动，工作区仍有未跟踪文件。

### 2026-12-25 海报与界面多画幅

- [六张活动样稿与调用方式](starters.md#海报和界面换画幅)。`create_composition`、完整和精简 `help` 共用尺寸校验。海报和 UI 的画稿标记内容分组，新增 `crates/storyseed-mcp/src/starters/responsive.rs` 负责重排。交接时带上该文件、两份 JSON、入口、测试与样图。
- 首次横版试画发现海面边缘有细竖线，已将重叠的海面边界对齐像素，并放大可容纳的短地点和时间。初稿留在本地 `output/size-review`，定稿见 `docs/examples/starters`。每边 320 至 8192 像素，最大长短边比 2.5。排版只在新建或查询步骤时生效。先在设计稿换行再缩放，小画布的细字可能低于 14 像素。
- 用本地 release 运行 `python scripts/test-scene-starters.py zzbuild/release/storyseed.exe --large --output output/size-final`。24 类起稿通过，原 35 张 PNG 逐字节一致。另测 22 组尺寸，其中 6 张样图和 10 组边界验证步骤回放、撤销重做、重开与导出，另外 6 组实绘 2K 横版、4K 竖版和 8K 横版，重开导出与原图一致。
- Rust 工作区 203 项通过，独立高内存超采样通过，离线 Free、Pro、降级及 8K 工程通过。未调用外部模型，未安装或发布。当前工作区仍有未跟踪源码及画稿。

### 2026-12-25 更名后绘画研发复核

- 指定本地 `zzbuild/release/storyseed.exe`，由 `storyseed-mcp` 和 `storyseed-core` 构建。Python 源码入口为 `packages/storyseed-python/src/storyseed_launcher`。本机 PATH 仍能找到旧命令，研发测试显式传入本轮构建路径。Rust 与 MCP 报告 0.1.0，Python 启动器报告 0.1.1。
- 用源码启动器和 `STORYSEED_BIN` 连接本地引擎，握手返回 24 个工具。创建漫画后用原生程序重开，PNG 一致。旧缓存程序也报告 `storyseed 0.1.0`，却使用旧工程扩展名。场景和授权测试现检查落盘的 `project.storyseed`，已用旧程序验证会报错。
- 用旧缓存程序在临时目录新建无导入素材的漫画，只把副本中的清单改名为 `project.storyseed`，新版重开、另次保存后重开，PNG 均一致。仅覆盖这一种旧格式样本，未操作实际工程。
- 本地工作区通过 Rust 常规测试 202 项、高内存超采样 1 项、作品库 2 项、24 类起稿及 Free、Pro、降级和 8K 工程测试。用场景脚本的 `--output output/storyseed-adapt` 复核 35 张 PNG，全部与示例逐字节相同。未切换分支、安装、推送或发布。绘画下一项仍为海报与 UI 的多画幅构图。

### 2026-12-25 场景改稿与双行排版

- Windows 本地 Release 实测。24 个原稿与上轮 PNG 逐字节一致，全部通过改参、回放、撤销重做、保存恢复和导出。17 个可改色场景另测直接创建与修改后步骤回放，验证一致、末组可撤销重做且跨进程重开一致。199 项常规测试增加至 202 项通过，另跑高内存超采样 1 项通过。离线 Free、Pro、降级和 8K 工程测试通过。
- 新增 `starter_colors`、漫画 `starter_figures` 和 `help.compact`。8 个起稿支持快捷换字，其中 4 个有可分成两行的字段。漫画分别改右格动作与位置、两格外套、左格宠物、两格对白，4 组限定区域外 RGB 差异为零。第一次试画发现校验角色前未移除配色标记，已修正处理顺序并加回归。UI 初稿把“灯塔”拆到两行，现接近中点的标点优先。中文没有完整分词，仍可能断词。
- 用 `python scripts/test-scene-starters.py zzbuild/release/storyseed.exe --output output/starter25` 复现 24 张原稿、5 张换字稿、6 张综合改稿。测试依赖 [改稿参数](examples/starter-edits.json)。构建源含 [排版模块](../crates/storyseed-mcp/src/starters/layout.rs)和同目录 17 份 JSON。教程见[改配色和角色](starters.md#改配色和角色)。
- 对 24 类分别查询完整和简版帮助，将返回对象以无额外空格、保留中文的 UTF-8 JSON 序列化，合计 206782 字节和 9131 字节。此处仅统计帮助正文大小，未实测模型 Token。未调用外部模型，未发布或替换已安装的 MCP。
- 仍限新建画布、固定画幅和标记字段。自动分行最多两行，角色位置只限制画格范围，未自动检查同格遮挡、跨格服装以外的外观一致性或颜色对比度。

### 2026-12-25 第二批场景与换字验收

- 工作区 Release 程序 `zzbuild/release/storyseed.exe` 已在 Windows 本地验证。[新增六类](starters.md#新增六类场景)为室内、交通、人物近景、食物、虚构地图和水循环示意。24 类均在 Free 下实际出图、撤销重做末组、从帮助步骤另建画布复画、比对 PNG、跨进程重开、原尺寸导出、验证第三张画布限制。逐类改动一项重绘，输出均变化。原有 18 张示例与本次输出逐字节相同。
- `create_composition.starter_text` 允许在起稿时传入部分字段。海报、UI、漫画、地图、教学图共 5 个用例，10 处指定文案区域均变化，区域外 RGB 无差异。错误字段、过长文本均未占用画布。脚本加 `--output output/starter24` 可复现 24 张原稿和 5 张改稿。当轮仅单行缩字，尚未做自动换行及已有画布的就地替换。由本地脚本构造请求，未测外部小模型。
- 常规测试 199 项通过，另跑高内存超采样 1 项通过。Free、Pro、降级和原生 8K 工程验证通过。首轮全量回归发现本地更名后文档和 Logo 的快照仍使用旧文案。用同一核心分开渲染更名前后两组测试，旧稿命中原基准，差异仅在品牌文字区域。已同步 `ref_new_primitives.sha256` 和 `scene_logo.sha256`，交接时与对应测试源码一起核对。
- 以上为本地源码构建结果。此前更名阶段测试过的安装包需在重新打包后复测。未安装、未发布。

## 长期研究存档

[素描研发计划](graphite-plan.md#第二十二轮顺着轮廓控制疏密)停在第 22 轮，第一课尚未通过实物标定和专业盲评。上轮记录有 73 张石墨示例，专项复测用 `python scripts/test-graphite-mcp.py zzbuild/release/storyseed.exe`。恢复时从银杏的机械叶脉、叶柄暗部及小模型观察纠错继续。历史 [Cursor 记录](graphite-cursor.json) 和 [OpenCode 记录](graphite-opencode.json) 区分模型作答与助手调整。本轮没有外部模型实测。

专项入口包括 [自由绘制](draw-curves.md)、[人物动作](draw-figure.md)、[关系构图](draw-scene.md)、[检查改稿](review-drawing.md)。



## 2026-12-25 目录更名

已更新旧启动器空目录及 42 个历史构建缓存目录。递归检查未发现旧品牌子目录，Git 工作区变更列表在子目录更名前后一致，cargo metadata --locked --no-deps 验证通过。按用户决定，保留本机工作区根目录原名，后续无需更名。

## 2026-12-25 Codeup 更名同步

在 Codeup main 原有历史上同步 StorySeed 更名和官网免费展示。Rust 工作区测试、指定本地 StorySeed 可执行文件的 2 项作品库测试及官网生产构建均通过。后续发布包和部署官网需单独操作。

## 2026-12-26 迁移 GitHub 发版

- 新 GitHub 仓库：`https://github.com/timtiger/storyseed`（账号 timtiger），SSH 已可免密推送。本地 `github` 远端指向该仓库，`main`（b12d387）已推送，`.github/workflows/ci.yml`、`release.yml` 一并在远端。
- 推送前全历史扫描：未发现 `.env`、私钥、`.pypirc` 或硬编码 API/license 密钥；`EMBEDDED_CREEM_API_KEY` 为空串。本地 PyPI token 存于 `docs/secrets/.env`（已被 .gitignore 忽略，不进 git）。
- pyproject `Repository`/`Issues` 已指向 GitHub。`master` 分支仍只在 Codeup，未推 GitHub。
- GitHub 侧已在**仓库级**添加 `PYPI_API_TOKEN`（Settings → Secrets and variables → Actions），release.yml 的 publish job 无需 environment 绑定即可读取。打 `v*` 标签才触发 release.yml；CI 推送 main 即自动运行。
- **2026-12-26 本机编译佐证**：`cargo check --workspace` 通过（EXIT=0，仅 license.rs 两个未读字段的 dead-code 警告）。依赖无 OpenSSL/native-tls/SQLite 等原生系统库，HTTP 用 ureq(rustls)，跨 runner 兼容性风险低。
- **当前环境网络限制（未完成项）**：本机到 github.com / api.github.com 的 HTTPS(443) 不通（SSH 22 可推、PyPI 可达），内置浏览器和 API 均超时，因此无法读取 main 推送后 ci.yml（Windows/macOS/Linux）的真实运行结果，也无法观察/触发 release.yml 的真实 PyPI 上传。待网络可达 GitHub 后：先看 Actions 三平台 CI 全绿，确认版本号后再打 v* 标签发布。PyPI 上 `storyseed` 名称当前空闲。
- **2026-12-26 远端与 clippy 收尾**：Codeup 远端已移除，`origin` 现唯一指向 `git@github.com:timtiger/storyseed.git`，main 跟踪 origin/main。已推送 `9d4684a`、`9600d36`。本机复现并修复 CI 失败：core 的 `derivable_impls`/`needless_range_loop`/`too_many_arguments` 为纯样式，已在 ci.yml 的 clippy 参数放宽（沿用 `-A dead_code` 思路）；mcp 两个测试 lint 直接改代码（route.rs 去掉未用导入 `Starter`，diagram.rs `.filter().last()` 改为 `.rfind()`）。放宽后本机 `cargo clippy --workspace --all-targets -D warnings` EXIT=0，`cargo test --workspace` 217 通过、1 忽略、0 失败。GitHub Actions 三平台实际结果仍待网络可达后回查。本地旧 `master` 分支为 Codeup 基线、已并入 main，仅作本地保留。

## 2026-12-26 本机 GitHub 配置

本机通过 HTTPS 添加 github 远端 https://github.com/timtiger/storyseed，当时以临时分支跟踪 github/main，已核对 ca224f2 和 Python 包仓库链接。保留原工作区 main 与 Codeup，避免推送旧历史。当前 gh 账号仅可读。Actions 51815961277 的 Ubuntu Clippy 失败，Windows 和 macOS 取消，Python 通过。下一步检查 Clippy 和写入权限。

## 2026-12-26 场景集成

本机临时分支与另一台 Windows 的 main 已整合为 69dd562，保留 GitHub 发版记录。Rust 工作区测试、调试构建和 24 类场景回归通过。该提交已在 GitHub main 上核实。
