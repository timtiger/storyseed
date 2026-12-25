# StorySeed 本地作品库

独立实验工具，需要 Python 3.10+ 和支持 draw_curves 的 StorySeed MCP 可执行文件。只处理可信的本地工程。以下命令从仓库根目录运行。

## 接续一次创作

先在原绘图会话调用 `save_project`，再执行入库。每次入库创建一个独立版本。工具复制 project.storyseed 和 assets，在新进程里重新打开副本，为每张画布导出 PNG。全部画布均无绘制命令时拒绝入库。已有旧存档时，工具无法发现另一个进程尚未保存的改动。

```powershell
python tools/project_shelf/shelf.py --library output/library add output/my-work --title "林间" --tag 素描 --engine zzbuild/release/storyseed.exe
python tools/project_shelf/shelf.py --library output/library find 素描
python tools/project_shelf/shelf.py --library output/library checkout <版本编号> output/next
```

用实际编号替换尖括号占位符。交给下一个 Agent 时，提供作品库目录和编号即可。find 每行返回一条 JSON。先 checkout 到不存在的新目录，再用 open_project 打开新目录的绝对路径。不要直接编辑库内 source。修改完成调用 save_project，重复 add 并加上 `--parent <原版本编号>`。父版本用于追溯，取出新版不依赖父版本。

## 让局部修改可以复用

入库时可多次指定 `--part pupil=cmp_001:1-27`。请使用该版本实际的画布编号和命令范围，首尾都计入。find 可按部件名搜索。取出后把对应 parts 项的 composition_id 和 command_range 交给 review_drawing，先预演，再用当前 revision 和 apply=true 执行。重新排序可能使范围变化，每次入库须重新核对。工具校验范围边界，部件名称由创作者指定。

## 存储与兼容

库根目录的 index.html 可离线浏览和搜索，gallery 子命令可重建网页。迁移时复制整个库。每个版本保留原生工程、素材、预览和 record.json。可在没有本脚本时复制 source 到库外并用兼容的 StorySeed 打开。取出前后核对源文件 SHA-256，用于发现意外损坏。预览哈希用来比较渲染结果，跨引擎版本不保证一致。每版全量复制，无自动去重。外部脚本、字体、原 exports 和聊天记录不入库。符号链接及目录联接不支持。不要将库和工作目录互相嵌套。

## 回归检查

```powershell
$env:STORYSEED_BIN=(Resolve-Path zzbuild/release/storyseed.exe).Path
python tools/project_shelf/test_shelf.py
```
