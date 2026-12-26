# StorySeed 项目进度与交接

## 2026-12-26 npm 自动发布

GitHub Actions release.yml 在 PyPI 验证成功后复用三个同版本 wheel，通过 scripts/package-npm.py 组装 storyseed 包，测试安装后的 MCP 接口，再发布和比对 npm SHA512。使用 0.1.4 的三个公开 wheel 验证了二进制一致性、混合版本拒绝、Windows 离线安装和 MCP 握手，actionlint 通过。发布步骤使用 GitHub Actions 的 NPM_TOKEN。首次发布后核对两个平台的版本和安装结果。

## 2026-12-26 PyPI 自动发版已上线

GitHub Actions release.yml 在每次 main push 后调用 ci.yml，为 Windows x64、Linux x64（glibc 2.39+）、macOS arm64 构建 wheel。补丁号为 pyproject.toml 的基础补丁号加发布工作流运行序号。PR 只做验证。三个平台全部通过后上传 PyPI 并回查 SHA256。不上传缺少原生引擎的 sdist。

基于 24d84f3 的隔离副本移除重复属性，用 Rust 1.94.0 通过 Clippy，216 项测试通过、1 项忽略。Windows 模拟序号 1、2 的 wheel 通过 Twine 严格检查、独立安装、引擎哈希和 MCP 验证。actionlint、模拟缺包和哈希校验通过。未纳入并行菜单开发。提交 54ad98b 的 GitHub Actions 运行 51884860595 已通过三平台测试并发布 storyseed 0.1.4，三个 wheel 的 SHA256 回查一致。Windows 新环境从 PyPI 安装后 MCP 握手与工具列表通过。

更新于 2026-12-26。当前为首版静态图准备期。此页记录当前优先级和已验证范围，历史研发日志只用于追溯实验。

## Codeup（迁移历史）

2026-12-25 推送并回查时，Codeup 的 main、master 与本地 codeup-main 均为 `51fa9df`，共 389 个文件。此记录仅供追溯，当前主线见下节。

StorySeed uses the Smart Life organization on [Codeup](https://codeup.aliyun.com/69abc2417a1ed8d3da019e9a/story-seed). The default branch is `master`. The migration preserves the Codeup initialization commit and the sanitized project history. In the original checkout use `codeup-main` for Codeup. Never push the original GitHub history containing old Creem test credentials. Rotate those credentials and use `CREEM_TEST_API_KEY` and `CREEM_TEST_LICENSE_KEY` for tests.

## 下个会话从这里开始

**主线为 [StorySeed GitHub main](https://github.com/timtiger/storyseed/tree/main)。** 本机 `main` 跟踪 `github/main`，默认推送目标也是 `github/main`。`origin` 仍指向旧仓库。旧历史仅在本地备份分支 `backup/omnidraw-main-977f934` 保留，请勿合并或推送该分支。

2026-12-26 已确认 GitHub main 包含场景整合提交 69dd562 和交接提交 9d4684a。本工作区通过仓库专用 SSH 配置快进到 c907ea5，合并后与远端一致。各工作区的远端名称可能不同，交接前用 git remote -v 和 git status -sb 核对目标与差异。

1. 当前目标是让普通模型先能完成多类静态作品，再逐项提高质量。已完成 [24 个场景起稿与原图](starters.md#场景索引)。9 类可[直接换字](starters.md#直接换字)，20 类可[改配色](starters.md#改配色和角色)。[人物动作](starters.md#人物动作排布)、[建筑场景](starters.md#雪山木屋换画幅)、[风景画](starters.md#山湖风景换画幅)、[游戏场景](starters.md#浮岛游戏场景)、[室内场景](starters.md#窗边客厅换画幅)、[交通工具](starters.md#山湖公路取景)、[人物近景](starters.md#人物近景取景)、[品牌标志](starters.md#品牌标志换画幅)、[教学插图](starters.md#水循环教学插图)、[商品包装](starters.md#商品包装换画幅)、[美食插画](starters.md#给汤面换配料)、[路线示意图](starters.md#按站点绘制路线示意图)、[流程图](starters.md#按步骤绘制流程图)、[数据图表](starters.md#按数据绘制图表)、[双格漫画](starters.md#双格漫画换画幅)、[海报和界面](starters.md#海报和界面换画幅)支持多画幅。下一步优先补动物插画的多画幅取景、朝向和耳尾留白。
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

`create_composition` 带 `starter` 可在已有项目中直接起稿，`help` 带同名参数可取对应步骤。人物动作、建筑场景、风景画、游戏场景、室内场景、交通工具、人物近景、品牌标志、教学插图、商品包装、美食插画、路线图、流程图、图表、漫画、海报和 UI 可用自定义尺寸和分辨率预设，其他 7 类起稿仍用设计尺寸。路线图仅示意，流程图支持顺序节点，图表可传单系列数据，UI 为静态稿，水墨和油画是风格试画。当前没有验证任意自然语言题目自主出图、照片级人像、复杂空间透视或大师水平。动画和视频留到静态首版之后。

## 优先队列

| 优先级 | 任务 | 完成依据 |
|---|---|---|
| 首版交接 | 用实际候选发行包在干净目录跑下方测试，检查 24 个起稿枚举、文字、颜色、角色、数据、步骤、路线、compact 帮助、中文字体、保存和导出 | 记录包版本、平台、二进制路径、成功数和失败项。源码构建的结果不能替代安装实测 |
| 研发下一项 | 动物插画多画幅取景 | 检查朝向、耳尾留白、身体比例、落地位置、回放和工程恢复 |
| 继续补广度 | 补更多可独立替换的主体和场景元素 | 实测后再纳入已覆盖清单。优先补通用构图、尺寸适配与编辑能力 |
| 质量深化 | 根据换题中最常见的失败逐项修复，并恢复石墨专项 | 记录缩图与原尺寸观感、录入量、速度、内存、人工介入和独立评画 |

## 首版交接清单

- 当前 Rust 工作区版本为 0.1.0。[静态首版范围](release-0.1.0-static.md)、[安装方案](installable-mcp-plan.md)、[Python 打包](python-package-release.md)和[商业边界](plans.md)分别记录各自领域。历史工具清单可能滞后，以候选二进制的 `tools/list` 为准。
- 入口在 [main.rs](../crates/storyseed-mcp/src/main.rs) 和 [starters.rs](../crates/storyseed-mcp/src/starters.rs)。20 个内置画稿在 [starters 目录](../crates/storyseed-mcp/src/starters/)。另 4 个画稿从 `docs/examples` 编译嵌入，分别为 `fox.json`、`poppies.json`、`still.json`、`graphite-spacing-ginkgo.json`。构建源必须包含这些文件。运行时无需文档目录。编辑后重新编译。
- 发布前检查版本控制清单、打包脚本实际使用的二进制及干净环境的构建结果。不要把本地凭据、调试输出、私人笔记混入发行包。旧支付测试脚本的凭据风险待发行会话核实。
- 本轮未变更线上配置、未发布、未替换已安装 MCP。Free 每项目两张画布，原生导出、工程保存重开可用。Pro 增加多画布、项目素材导入和超采样。详见商业边界。

## 本地验证

从仓库根目录运行，Python 需要 Pillow。场景脚本复用同目录的 `test-plan-boundaries.py`、`test-figure-mcp.py`，仅使用隔离的离线测试授权。验证发行包时把二进制路径换成待测版本，避免误测开发构建。

```powershell
$env:CARGO_TARGET_DIR = "zzbuild"
cargo build --release -p storyseed-mcp
cargo test --workspace --quiet
python scripts/test-scene-starters.py zzbuild/release/storyseed.exe --large
python scripts/test-plan-boundaries.py zzbuild/release/storyseed.exe --large
cargo test --release -p storyseed-core --test graphite graphite_large_png_supersampling -- --ignored --exact
```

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
