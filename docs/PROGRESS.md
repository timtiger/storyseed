# StorySeed 项目进度与交接

更新于 2026-12-25。当前为首版静态图准备期。此页记录当前优先级和已验证范围，历史研发日志只用于追溯实验。

## Codeup

StorySeed uses the Smart Life organization on [Codeup](https://codeup.aliyun.com/69abc2417a1ed8d3da019e9a/story-seed). The default branch is `master`. The migration preserves the Codeup initialization commit and the sanitized project history. In the original checkout use `codeup-main` for Codeup. Never push the original GitHub history containing old Creem test credentials. Rotate those credentials and use `CREEM_TEST_API_KEY` and `CREEM_TEST_LICENSE_KEY` for tests.

## 下个会话从这里开始

1. 当前目标是让普通模型先能完成多类静态作品，再逐项提高质量。已完成 [24 个场景起稿与原图](starters.md#场景索引)。每类一张基础稿，8 类可[直接换字](starters.md#直接换字)，17 类可[改配色](starters.md#改配色和角色)，漫画可换姿势和宠物。下一步优先验证不同画幅下的布局与主体遮挡。
2. 先看 `git status --short`、[场景教程](starters.md)、本页测试结果，核对当前分支、代码、二进制是否一致。本地工作区有较多未跟踪的功能文件。切换机器、工作树或只拉远端分支前，需确认所需文件已经随代码交接。
3. 研发会话负责引擎、画稿、示例和本地回归。另一个会话可能负责首版打包、安装验证和上线。当前没有确认发行包或线上版本包含本轮功能。并行改动时先核对差异，尤其是 MCP 的 main.rs、README 和网站说明。此记录不授予发布权限。
4. 每轮收尾更新此页的日期、可复现结果、已知问题和下一项。保留历史研究链接。当前无存量用户，调整指令和渲染算法无需背负旧版兼容要求。保证当前版本的回放、工程恢复和性能。

## StorySeed 本地更名（2026-12-25）

官网、作品库、MCP 帮助和产品文档已采用 StorySeed。MCP 服务名为 `storyseed`。Python 启动器新增 `storyseed` 入口，保留 `omnidraw` 包名和命令、Rust 二进制名、`OMNIDRAW_*` 配置及 `project.omnidraw` 格式。

网站生产构建通过，MCP 测试 106 项、作品库测试 2 项通过。使用本地 debug 二进制，按 pyproject.toml 解析的两个 Python 入口均完成握手并列出 24 个工具。Windows 隔离环境已验证 wheel 安装，新旧命令均能定位包内程序。下一步在发布前核对域名、支持邮箱和支付页面。未发布。

## 场景覆盖

| 范围 | 本地已跑通的起稿 | 下一个换题检查 |
|---|---|---|
| 品牌与商业 | logo、poster、product | 换品牌名与配色，长标题不越界，包装主次可辨 |
| 界面与信息 | ui、diagram、chart、map、education | 换中文长文案，流程分支，数据驱动柱高与刻度 |
| 人物与叙事 | comic、figure、portrait、animal、game | 换角色动作和场景，气泡不挡脸，连续两格角色一致 |
| 环境与空间 | landscape、architecture、solids、interior、transport | 换观察角度，检查近远、遮挡和摆放 |
| 传统媒介与静物 | graphite、ink_wash、oil、watercolor、still_life、food | 对照实物检查笔触、材质、虚实和光向 |

`create_composition` 带 `starter` 可在已有项目中直接起稿，`help` 带同名参数可取原始步骤。起稿使用设计尺寸，可填底色。自定义尺寸和 2K、4K、8K 走普通画布。图表使用示例数据，UI 为静态稿，水墨和油画是风格试画。当前没有验证任意自然语言题目自主出图、照片级人像、复杂空间透视或大师水平。动画和视频留到静态首版之后。

## 优先队列

| 优先级 | 任务 | 完成依据 |
|---|---|---|
| 首版交接 | 用实际候选发行包在干净目录跑下方测试，检查 24 个起稿枚举、三类改稿字段、compact 帮助、中文字体、保存和导出 | 记录包版本、平台、二进制路径、成功数和失败项。源码构建的结果不能替代安装实测 |
| 研发下一项 | 同一主题试做横版和竖版，先从海报和 UI 的文字、主体区域及边距开始，再测试双格漫画重新排版。保留初稿和修订稿 | 验证长文换行、主体遮挡、跨格人物一致性，检查哪些问题可以由工具反馈和修正 |
| 继续补广度 | 补更多可独立替换的主体和场景元素，测试横版地图和方形食物图 | 实测后再纳入已覆盖清单。优先补通用构图、尺寸适配与编辑能力 |
| 质量深化 | 根据换题中最常见的失败逐项修复，并恢复石墨专项 | 记录缩图与原尺寸观感、录入量、速度、内存、人工介入和独立评画 |

## 首版交接清单

- 当前 Rust 工作区版本为 0.1.0。[静态首版范围](release-0.1.0-static.md)、[安装方案](installable-mcp-plan.md)、[Python 打包](python-package-release.md)和[商业边界](plans.md)分别记录各自领域。历史工具清单可能滞后，以候选二进制的 `tools/list` 为准。
- 入口在 [main.rs](../crates/omnidraw-mcp/src/main.rs) 和 [starters.rs](../crates/omnidraw-mcp/src/starters.rs)。17 个内置画稿在 [starters 目录](../crates/omnidraw-mcp/src/starters/)。另 7 个画稿从 `docs/examples` 编译嵌入，分别为 `sunset.json`、`cabin.json`、`figure-poses.json`、`fox.json`、`poppies.json`、`still.json`、`graphite-spacing-ginkgo.json`。构建源必须包含这些文件。运行时无需文档目录。编辑后重新编译。
- 当前目录有未跟踪源码和示例。发布前检查版本控制清单、打包脚本实际使用的二进制及干净环境的构建结果。不要把本地凭据、调试输出、私人笔记混入发行包。旧支付测试脚本的凭据风险待发行会话核实。
- 本轮未变更线上配置、未发布、未替换已安装 MCP。Free 每项目两张画布，原生导出、工程保存重开可用。Pro 增加多画布、项目素材导入和超采样。详见商业边界。

## 本地验证

从仓库根目录运行，Python 需要 Pillow。场景脚本复用同目录的 `test-plan-boundaries.py`、`test-figure-mcp.py`，仅使用隔离的离线测试授权。验证发行包时把二进制路径换成待测版本，避免误测开发构建。

```powershell
$env:CARGO_TARGET_DIR = "zzbuild"
cargo build --release -p omnidraw-mcp
cargo test --workspace --quiet
python scripts/test-scene-starters.py zzbuild/release/omnidraw.exe
python scripts/test-plan-boundaries.py zzbuild/release/omnidraw.exe --large
cargo test --release -p omnidraw-core --test graphite graphite_large_png_supersampling -- --ignored --exact
```

### 2026-12-25 场景改稿与双行排版

- Windows 本地 Release 实测。24 个原稿与上轮 PNG 逐字节一致，全部通过改参、回放、撤销重做、保存恢复和导出。17 个可改色场景另测直接创建与修改后步骤回放，验证一致、末组可撤销重做且跨进程重开一致。199 项常规测试增加至 202 项通过，另跑高内存超采样 1 项通过。离线 Free、Pro、降级和 8K 工程测试通过。
- 新增 `starter_colors`、漫画 `starter_figures` 和 `help.compact`。8 个起稿支持快捷换字，其中 4 个有可分成两行的字段。漫画分别改右格动作与位置、两格外套、左格宠物、两格对白，4 组限定区域外 RGB 差异为零。第一次试画发现校验角色前未移除配色标记，已修正处理顺序并加回归。UI 初稿把“灯塔”拆到两行，现接近中点的标点优先。中文没有完整分词，仍可能断词。
- 用 `python scripts/test-scene-starters.py zzbuild/release/omnidraw.exe --output output/starter25` 复现 24 张原稿、5 张换字稿、6 张综合改稿。测试依赖 [改稿参数](examples/starter-edits.json)。构建源含 [排版模块](../crates/omnidraw-mcp/src/starters/layout.rs)和同目录 17 份 JSON。教程见[改配色和角色](starters.md#改配色和角色)。
- 对 24 类分别查询完整和简版帮助，将返回对象以无额外空格、保留中文的 UTF-8 JSON 序列化，合计 206782 字节和 9131 字节。此处仅统计帮助正文大小，未实测模型 Token。未调用外部模型，未发布或替换已安装的 MCP。
- 仍限新建画布、固定画幅和标记字段。自动分行最多两行，角色位置只限制画格范围，未自动检查同格遮挡、跨格服装以外的外观一致性或颜色对比度。

### 2026-12-25 第二批场景与换字验收

- 工作区 Release 程序 `zzbuild/release/omnidraw.exe` 已在 Windows 本地验证。[新增六类](starters.md#新增六类场景)为室内、交通、人物近景、食物、虚构地图和水循环示意。24 类均在 Free 下实际出图、撤销重做末组、从帮助步骤另建画布复画、比对 PNG、跨进程重开、原尺寸导出、验证第三张画布限制。逐类改动一项重绘，输出均变化。原有 18 张示例与本次输出逐字节相同。
- `create_composition.starter_text` 允许在起稿时传入部分字段。海报、UI、漫画、地图、教学图共 5 个用例，10 处指定文案区域均变化，区域外 RGB 无差异。错误字段、过长文本均未占用画布。脚本加 `--output output/starter24` 可复现 24 张原稿和 5 张改稿。当轮仅单行缩字，尚未做自动换行及已有画布的就地替换。由本地脚本构造请求，未测外部小模型。
- 常规测试 199 项通过，另跑高内存超采样 1 项通过。Free、Pro、降级和原生 8K 工程验证通过。首轮全量回归发现本地更名后文档和 Logo 的快照仍使用旧文案。用同一核心分开渲染更名前后两组测试，旧稿命中原基准，差异仅在品牌文字区域。已同步 `ref_new_primitives.sha256` 和 `scene_logo.sha256`，交接时与对应测试源码一起核对。
- 以上为本地源码构建结果。此前更名阶段测试过的安装包需在重新打包后复测。未安装、未发布。

## 长期研究存档

[素描研发计划](graphite-plan.md#第二十二轮顺着轮廓控制疏密)停在第 22 轮，第一课尚未通过实物标定和专业盲评。上轮记录有 73 张石墨示例，专项复测用 `python scripts/test-graphite-mcp.py zzbuild/release/omnidraw.exe`。恢复时从银杏的机械叶脉、叶柄暗部及小模型观察纠错继续。历史 [Cursor 记录](graphite-cursor.json) 和 [OpenCode 记录](graphite-opencode.json) 区分模型作答与助手调整。本轮没有外部模型实测。

专项入口包括 [自由绘制](draw-curves.md)、[人物动作](draw-figure.md)、[关系构图](draw-scene.md)、[检查改稿](review-drawing.md)。

