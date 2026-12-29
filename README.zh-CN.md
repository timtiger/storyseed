# StorySeed

**让你的 AI 拥有自己的画布。** 通过 MCP 让助手画图、修改画稿、制作动画。StorySeed 在本机渲染，导出 PNG 或 MP4 后还能打开工程继续改。

[在线演示](https://timtiger.github.io/storyseed/) · [English](README.md) · [作品与复现方法](docs/showcase/README.md) · [使用反馈](#使用反馈)

## 下载安装

StorySeed 是给 AI 助手使用的本地 MCP 服务。下列两种方式任选一种，都包含编译好的引擎，**无需下载源码或安装 Rust**。

支持 Windows x64、Linux x64（glibc 2.39+）和 Apple Silicon Mac（macOS 11+）。

### 方式一 · npm 自动安装（推荐）

安装 [Node.js LTS](https://nodejs.org/zh-cn/download)（最低 18）。在支持 `mcpServers` 的客户端中，将下面的 `storyseed` 一项合并到 MCP 配置，保留已有服务。重新加载客户端，首次启动时 npx 会自动从 [npm 下载 StorySeed](https://www.npmjs.com/package/storyseed)。

```json
{
  "mcpServers": {
    "storyseed": { "command": "npx", "args": ["-y", "storyseed"] }
  }
}
```

### 方式二 · 从 [PyPI](https://pypi.org/project/storyseed/#files) 安装

在终端运行以下命令。

```sh
python -m pip install --upgrade storyseed
```

将上方配置中 `storyseed` 的值替换为 `{"command": "storyseed"}`，再重新加载客户端。找不到命令时，请填入可执行文件的完整路径。

### 画第一幅漫画

确认助手能看到 StorySeed 的 `create_project` 工具后，在可写的工作目录里试试这句话。

> 用 StorySeed 新建工程「日出」，用 comic 起稿做一幅两格漫画。左边写“明早去看日出吗？”，右边写“带上猫就去。”先给我看预览，再保存工程并导出 sunrise.png。

想换对白，可以让助手用同一起稿再做一版，只换右边那句话。[查看对白字段与全部 24 个起稿](docs/starters.md)。

## 使用反馈

装不上、找不到工具，或导出的图用不上，都欢迎[在 GitHub 留一句话](https://github.com/timtiger/storyseed/issues/new/choose)。例如“我想把两格漫画放进课件，导出后右边的对白被截掉了。”知道系统和客户端的话，顺便写上就好。没有 GitHub 账号，也可以在介绍 StorySeed 的原帖下留言。

可以让助手先帮你写草稿。

> 请把我刚才用 StorySeed 想做的事、预期和实际结果写成一句反馈。只写草稿给我检查，不要发送。省略原稿、聊天记录、个人信息、路径、密钥、工作台链接和完整日志。

提交前请自己再检查一遍，GitHub Issue 和公开评论都能被其他人看到。

## 作品展示

<p align="center">
  <img src="docs/showcase/meadow.gif" width="400" alt="从草叶到花茎，再到三朵红黄野花的绘制过程">
</p>

**《野花》** 用 35 条绘制指令生成 251 笔。动图每帧执行一条指令，一圈花瓣或一排草叶可以同时出现。[查看复现步骤](docs/showcase/README.md#meadow) · [下载 MP4](docs/showcase/meadow.mp4)

| [水彩罂粟](docs/examples/poppies.json) | [两格漫画](docs/starters.md) | [石墨渡鸦](docs/examples/graphite-stump-raven.json) |
|:---:|:---:|:---:|
| ![水彩罂粟](docs/examples/poppies-watercolor.png) | ![两格漫画](docs/examples/starters/comic.png) | ![石墨渡鸦](docs/examples/graphite-stump-raven.png) |

## 接下来可以试什么

- **学画画** · [曲线、水彩和石墨](docs/draw-curves.md) · [人物与姿态](docs/draw-figure.md) · [检查和调整笔迹](docs/review-drawing.md)
- **做短片** · [六镜头剧本《最小的脚步》](docs/examples/summit.json) · [动画、剪辑与配音](docs/video.md)
- **参与开发** · [源码构建](README.md#build) · [Python 启动器](README.md#local-installable-mcp) · [开发进度](docs/PROGRESS.md)

渲染在本机执行，AI 客户端仍可能调用云端模型。导出无声 MP4 不需要 Python。生成本地配音需要另装语音模型。工程文件名为 `project.storyseed`。
