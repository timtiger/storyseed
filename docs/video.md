# 用 StorySeed 制作动画、剪辑和配音

支持时间轴的新版 StorySeed 可以在一张画布上为 1～4 个人物安排动作。打开工程、改动作、预览单帧和导出无声 MP4 均可离线完成。Python 和 npm 安装包中的原生引擎内置 OpenH264 编码和 MP4 封装，无需安装 FFmpeg、修改 PATH 或在首次导出时下载组件。

在 MCP 客户端查看工具列表，确认有 `set_timeline`、`preview_frame` 和 `export_video`。本地开发版导出成功时会返回 `"encoder":"openh264"`。若仍提示安装 FFmpeg，请核对实际启动的 StorySeed 版本和路径。旧版引擎可能缺少视频工具或使用外部编码器。

## 本地中文配音

开发版提供可选的 `synthesize_dialogue`。已有配音随工程保存，直接播放或导出时可以跳过模型安装。要生成新台词，请准备 Python 3.12 和 pip。使用包含本功能的 StorySeed 启动器或原生程序，在终端查看状态，按需选择下列模型。源码开发时可把命令中的 `storyseed` 换成本地编译的程序路径。

```sh
storyseed voices status
storyseed voices install kokoro
storyseed voices install qwen
storyseed voices install qwen17
```

首次准备需要联网，默认在用户目录的 `.storyseed/voices` 下建立独立环境，下载并校验模型。Kokoro INT8 压缩包约 147 MB，Qwen3-TTS 0.6B CustomVoice 两份权重合计约 2.49 GB，另需预留依赖和解压空间。默认位置会自动识别。工作台的「声音 → 本地配音模型」会刷新状态，MCP 可读取 `get_media.speech`。其中 `configured` 只检查解释器和主要文件，首次合成才会加载引擎。推理在本地 CPU 运行，MCP 启动和合成均不会自动下载模型。

如有多个 Python 版本，可将 `STORYSEED_SETUP_PYTHON` 指向安装用的 Python 3.12。自定义模型目录时，终端和 MCP 启动环境需使用相同的 `STORYSEED_VOICE_HOME` 绝对路径。原有脚本 `python scripts/prepare-speech.py kokoro --home 目录` 仍可使用。显式设置的 `STORYSEED_TTS_PYTHON` 优先于自动发现，若解释器已经移动，请清除或更新此设置。

千问 1.7B 的两份权重合计约 4.52 GB，单独存放在 `qwen17` 目录。已安装 0.6B 时，安装脚本会校验并复制相同文件。在本次 Windows CPU 测试中，1.7B 推理进程的峰值工作集约 11.1 GiB。实际耗时和内存占用会受台词、硬件和系统负载影响。

在打开的工程中调用 `synthesize_dialogue`，例如让两个人物说话。

```json
{
  "engine": "qwen",
  "voices": {"violet": "vivian", "jade": "serena"},
  "lead": 0.35, "gap": 0.2, "fps": 24,
  "lines": [
    {"character": "violet", "text": "你听，是谁在敲窗户？", "gesture": "surprise"},
    {"character": "jade", "text": "是小雨点！它想跟我们一起跳舞。", "gesture": "wave"},
    {"character": "violet", "text": "那就一起跳吧！", "gesture": "jump"}
  ]
}
```

换成 `"engine":"kokoro"` 时可以使用 `"voices":{"violet":"3","jade":"58"}`。音色编号为字符串。一次可安排 1～4 句顺序对白，每句最多 56 个字符，含前导和句间停顿共不超过 30 秒。`lead` 和 `gap` 按秒计，均为 0～3 秒，默认各 0.25 秒。`fps` 为 12～30，默认 24。每批新台词只加载一次模型。工程会复用同一引擎、音色、文本和合成参数对应的 WAV，调整句间停顿或动作无需再合成。分享工程时请留意其中包含台词、表演提示和录音。

## 豆包云端配音

开发版可选火山引擎[豆包语音合成 2.0](https://www.volcengine.com/docs/6561/1598757)。合成在云端完成，无需下载权重或安装本地配音环境。Kokoro 和千问仍在本地运行。仅打开工程、查看音色、播放录音和导出成片不会触发云端合成。

1. 在火山引擎的豆包语音控制台开通语音合成 2.0 字符版，核对费用和可用音色。使用新版语音控制台的 API Key。智能体里的声音不保证对 API 开放。
2. 在启动 MCP 的环境中设置 `STORYSEED_DOUBAO_API_KEY`，重启进程。请把密钥留在自己的密钥管理工具中，避免写进聊天、台词、工程或版本库。运行 `storyseed voices status` 可查看配置状态。`configured` 只反映本机是否设置了密钥，不会联网检查权限、余额或音质。
3. 在已有对白的镜头中打开「角色配音」，选择「豆包 2.0」，可从 Vivi、小何、云舟等 12 个候选中挑选，或通过「其他音色 ID」填写控制台提供的 2.0 预置音色 ID。候选名单是静态的，实际可用范围以账户为准。可设置表演提示和 0.8～1.2 倍语速，语速取到百分位。豆包不使用千问的种子、温度或本地音量平衡。
4. 选「豆包试听」并确认后，如无工程缓存，StorySeed 会向火山引擎发送这句台词、音色、语速和表演提示。试听也可能产生费用。选「同一句的录音」可直接回听旧版本。满意后点「应用并重绘」。

MCP 可以先用 `get_media` 查看 `speech.doubao.voices` 中的音色 ID 与名称。用 `set_voices` 保存角色音色，或像下面这样临时指定。以下 `synthesize_dialogue` 示例默认只查工程缓存。

```json
{
  "engine": "doubao",
  "voices": {"narrator": "zh_female_xiaohe_uranus_bigtts"},
  "lines": [{"character": "narrator", "text": "你看，最上面那颗葡萄，有两块亮斑。", "style": "像在美术馆里和朋友轻声聊天。", "speed": 0.95}]
}
```

只有用户同意把内容交给服务商并承担可能的费用时，才在本次请求顶层加入 `"allow_cloud": true`。同一批最多 4 句，每个缺少缓存的不同读法分别请求一次。程序不自动重试。如果中途失败或总时长超过限制，本批新录音不会保存，已发送的请求仍可能计费。建议先试一句。成功后工程保存台词、提示、音色和 WAV，重开时可离线复用。密钥和这次的授权标记不会写入工程。

## 对比同一句的不同读法

在工作台「角色配音」中，先播放「原录音」。试用千问时，普通话对白可以从 Vivian、Serena、Uncle Fu 开始。音色原生语言和方言见[千问官方音色表](https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice)。切换到 1.7B 后可以填写表演提示。保持台词和音色相同，先试一遍空提示，再加一句具体的表演要求，比较停顿和重音。

```json
{
  "engine": "qwen17",
  "voices": {"jade": "serena"},
  "lines": [{
    "character": "jade",
    "text": "是小雨点！听，它在给我们打节拍呢。",
    "style": "先惊喜地认出小雨点，停一停，再轻声邀请朋友仔细听。",
    "seed": 42, "temperature": 0.9, "polish": true
  }]
}
```

| 每句可选参数 | 用途 |
|---|---|
| `style` | 仅千问 1.7B，最多 100 字。提示可描述语气、节奏、情绪，效果需试听。 |
| `seed` | 两种千问通用，默认 42。「换一遍读法」会递增种子并生成试听。 |
| `temperature` | 两种千问通用，0.5～1，默认 0.9。先固定种子，再试着小幅降低。 |
| `speed` | 仅 Kokoro，0.8～1.2，默认 1。小于 1 会放慢语速。 |
| `polish` | 适用于三种引擎。缩短过长的首尾空白并调整整句增益，保留句内停顿。MCP 默认为关闭，工作台换模型时默认开启。 |

点击「生成试听」，交替播放原录音和新试听。确认后再「应用并重绘」。修改任何一项参数都会取消待应用的试听选择，之前生成的录音仍在素材列表中。若原音读错了字，调音量无法纠正发音，请换一次读法或音色。旧工程仍可复用未调参的原录音。

开发复测可运行 `python scripts/test-speech.py zzbuild/release/storyseed.exe --engine qwen17 --directed --change`。要减少音量差异对判断的影响，可用 `python scripts/compare-voices.py a.wav b.wav c.wav --out comparison.wav`。脚本需要 NumPy 和 FFmpeg，按输入顺序拼接 2～8 条单声道 24 kHz、16 位 WAV，只对每段调整固定增益，保留原始停顿和语速。

### 一次试三版

工作台选择千问，点「一次试三版」。程序保留音色、台词、温度和表演提示，依次使用当前种子及后两个整数。新合成的几版共用一次模型加载。可以在「同一句的录音」里反复切换，连同以前保存在工程里的版本一起试听。选择后会载入这版的声音参数，点击「应用并重绘」才会写入剪辑。

MCP 调用 `synthesize_dialogue` 时可传 `"alternatives": true`，传入同一人物、同一句台词的 1～4 种读法，逐个指定 `seed` 或 `style`。省略动作、帧率、开场留白和句间停顿。结果的 `takes` 数组按输入顺序列出 `source`、`seconds` 和 `speech`，选择其中一条的 `source` 交给 `replace_dialogue`。此时不产生连续对白的时间轴。

如果录音开头只有不超过约 120 毫秒的短音，紧接着停顿至少约半秒，工作台会在本次试听中提示复听开头。MCP 的 `takes` 或 `cues` 中可查看 `opening_gap_ms`。这是按波形判断的提示，有意的犹豫也可能触发。请听原声确认，程序不会自动删音或改台词。

## 角色声音和口型同步

要让角色跨镜头使用同一个声音，先读 `get_media.cast`，再用 `set_voices` 保存该引擎的完整角色表。下例为千问保存两个角色。

```json
{"engine":"qwen","voices":{"violet":"vivian","jade":"serena"}}
```

每个引擎最多保存 16 个角色，传空表可清除该引擎的分配。录音和已有剪辑会保留。下次调用 `synthesize_dialogue` 时可以省略 `voices`。想临时试听另一种声音，可单独提交一句并传 `"voices":{"jade":"aiden"}`，不会改变默认分配。在工作台的预览素材下拉框按引擎、音色和台词选择录音，按播放试听。MCP 可从 `get_media.sources` 中读取对应的 `speech` 信息。

合成工具保存新素材，并返回按 WAV 采样数算出的时间安排。已有动画和剪辑保持原样。应用到短片时按以下步骤操作。

1. 将返回的 `fps`、`frames`、`dialogue` 复制到 `set_timeline` 的 `timeline` 对象，与 `actors` 同级。角色 ID 须与台词一致。按角色 ID 把 `cues` 中非空的 `action` 加到对应人物，先检查与已有动作是否重叠。支持挥手、跳跃、惊讶和眨眼，太短的挥手或跳跃改为眨眼。用 `preview_frame` 检查画面，确认后调用 `save_project`。
2. 用 `export_video` 导出动画画面。将画面作为 `clips`，连同返回的 `tracks`、`captions` 和当前剪辑版本号交给 `set_edit`。复用已有剪辑时注意总共只能放 4 条附加音轨。
3. 用 `export_edit` 导出成片。搬移工程时保留 `project.storyseed`、`assets` 和剪辑引用的 `exports` 素材。修改一句后重新生成时间安排，后续台词和字幕会跟随新的时长移动。

每条 `dialogue` 包含角色 `character`、工程内的 WAV 编号 `source` 和相对镜头开头的秒数 `delay`。同一角色的台词不能重叠或超出镜头。口型按录音响度变化，`preview_frame` 返回的 `mouths` 只列出当前有对白的角色，0 表示闭嘴，8 表示张口最大。此版本没有识别具体音素。未提供 `dialogue` 的镜头沿用原有表情。

口型在 `export_video` 时画进画面。若在剪辑中移动音轨、替换录音或裁掉片头，请同步调整相应的镜头时间与字幕，重新渲染并替换片段。只移动成片音轨会造成声画错位。已有 WAV 的口型可离线重绘，运行 `python scripts/test-lips.py zzbuild/release/storyseed.exe` 可免模型验证。

完整示例见 [双人短片测试](../scripts/test-speech.py)。开发测试额外使用系统 FFmpeg 做解码检查。设置好上述环境变量后，可运行 `python scripts/test-speech.py zzbuild/release/storyseed.exe --engine qwen --change` 验证单句修改。用语音环境的 Python 运行 `scripts/benchmark-speech.py kokoro --out output/voice-check` 可记录同一句的两次推理耗时、峰值内存和第一遍录音。将引擎换为 `qwen` 可对照测试。指定自定义模型目录时同样传入 `--home`，请使用新的输出目录。Windows 基准测试另需在语音环境中安装 `psutil`。

## 在工作台修改一句对白

打开有口型时间轴的工程，调用 `open_studio`，在本机浏览器打开返回的临时地址。请先保存其他剪辑修改，再改配音。

1. 在预览下方的「角色配音」选择镜头和台词。播放器可先听原声。选择说话角色、模型和音色，输入新台词。
2. 点击「生成试听」。相同台词、音色、引擎和参数会复用工程录音。新试听会作为素材保留，剪辑仍然使用原声。可[对比几种读法](#对比同一句的不同读法)。
3. 确认后点击「应用并重绘」。程序会保存新版本，按录音长度调整本句字幕和口型、对应时段的动作、后续对白的时间。切换角色会改变说话人，肢体动作仍归原角色。音量和角色默认音色会保留。

反复换同一句录音时，工程会自动保留动作时间的小数部分，以及因片段变短而暂时缩短的灯光渐变长度。预览和导出仍按整帧绘制。手动提交新的动作时间轴（含「保存并重绘」）会以这次确认的整帧位置为准。只想试听时用「生成试听」，无需重绘。
4. 点击「试看与试听」检查有声效果。满意后填写新文件名导出。此前的 MP4 保持原样。

支持下文的关联镜头剪辑，也支持旧工程中一段完整的动画 MP4。每句需有一条按顺序排列的对白音轨、一条对应字幕及合成 WAV。普通素材混剪、裁切、目标字幕已改写、时间冲突或动作时长不足时，请单独调整时间轴和剪辑。渲染期间若 AI 或其他窗口已修改目标镜头或剪辑，程序会拒绝旧版本写入。请先复制未保存的台词，再重新载入工程。

AI 也可调用 `synthesize_dialogue` 试听单句，再调用 `replace_dialogue`。从最新 `get_media` 中取 `revision`、选中画布的 `id`（传给 `composition_id`）和 `animation`。传入从 0 开始的对白序号 `line`、角色 ID `character` 和试听返回的 `tracks[0].source` 作为 `source`。成功后用新版本号调用 `export_edit` 导出。

## 多镜头对白剪辑

每个镜头单独建一张画布，分别调用 `set_timeline` 设置人物和对白。剪辑为空时，工作台点「组合动画镜头」会依画布顺序渲染、关联并保存。片段上方的时间轴按实际时长排布。拖动紫色镜头或用「前移」「后移」调整顺序，绿色字幕和对白跟随移动。点字幕可选中对应录音。重排后请先保存剪辑，再修改台词。

1. 通过 MCP 组合时，从 `get_media` 读取当前剪辑版本及每张画布的 `id`、`animation`，替换示例中的值，调用 `assemble_dialogue`。

```json
{
  "revision": 0,
  "shots": [
    {"composition_id": "cmp_001", "animation": "第一镜的动画标记"},
    {"composition_id": "cmp_002", "animation": "第二镜的动画标记"}
  ],
  "crossfade": 0.4
}
```

2. 组合限 1～12 个不同镜头，合计 1～24 句对白，叠化前总时长不超过 300 秒。对白依次排列，叠化时需留足静音间隔。前 N 条音轨和字幕逐句对应，最多再加 4 条按成片绝对时间播放的独立音轨。改稿仅重绘目标镜头，字幕、音量和其他镜头的素材会保留。目标句的字幕已手工修改时，请先确认如何保留该文字。
3. 用 `arrange_dialogue` 传入当前版本、完整的镜头顺序（如 `"order":["cmp_002","cmp_001"]`）和可选的 `crossfade`。此操作只返回草稿，可将结果交给 `set_edit` 保存。最后用 `export_edit` 导出。组合后若另改了源画布或动画，需重新渲染。已有剪辑时再次组合需要显式设置 `replace: true`，会重建剪辑并丢弃手调内容，请先备份工程。

镜头支持在 `timeline` 中添加 `"camera":{"from":1,"to":1.12,"anchor":[60,45]}`，围绕画布百分比坐标缓慢推进或拉远，倍率 1～1.6。灯光示例为 `"lights":[{"at":[35,77],"radius":16,"start":24,"end":60,"fade":4}]`。暖光在人物身后，半径按画布高度百分比计算，结束帧不亮，淡入和淡出各占 4 帧。最多 12 段。

可参考[《给小船留一盏灯》分镜](examples/harbour.json)。准备好千问 1.7B、媒体组件和命令行 FFmpeg 后运行 `python scripts/harbour.py zzbuild/release/storyseed.exe output/my-harbour`，使用新目录生成五镜头工程及成片。已有工程只要保留素材和引用的镜头视频，重新剪辑导出无需安装语音模型。

## 只重拍一个镜头

例如，想让《最小的脚步》里的姐妹晚几帧击掌，又想保留已选的声音和手调字幕。先保存剪辑，处理完正在试听的对白，再选第五个关联片段，点「调整动作」。

1. 在「角色」里选「双人击掌」，选中这次击掌。把开始、结束帧各增加 3。两人都要站稳，动作不能越过片尾。也可以选择单个角色，增删行走、转身、点头或表情。帧号使用这个镜头的帧率，从 0 开始。
2. 拖到起止帧的中点看两只手是否碰到，再检查动作前后。可以单独调低「镜头音效」里的击掌音量。这里预览单帧，听声音要在保存后回到剪辑工作台。
3. 点「保存并重绘」。只生成一个新的镜头文件，原片段文件保留。试听整片满意后，再用新文件名导出。点「取消」会丢弃本次动作草稿。

AI 可用同一流程。先读 `get_media` 里的剪辑版本 `revision`、目标画布 `id` 和标记 `animation`，再从 `get_composition_info` 复制完整的 `timeline`。只改副本，用 `preview_frame` 传 `composition_id`、`timeline` 和 `frame` 试画。试画不会写回工程，也不会切换工作台的跟随画面。

调用 `retake_shot` 时一起传入原来的 `revision`、`composition_id`、`animation` 和改好的完整 `timeline`。必须保留 `fps`、`frames` 和 `dialogue`。动作、机位、灯光和镜头音效可以一起改。保存后重新读取版本和动画标记。若别人已修改该镜头或剪辑，先读新内容，核对差异后再改。替换台词仍用 `replace_dialogue`。

## 人和 AI 共用的剪辑工作台

AI 可以直接通过 MCP 工作。需要看画面或手动调整时，打开工程后调用 `open_studio`，在本机浏览器打开返回的临时地址。页面只监听本机回环地址。持有地址的人可以读取素材和保存剪辑，请勿分享链接。调用 `close_studio`、切换工程或关闭 MCP 会让链接失效。

1. 在左上角选择画布、动画帧或素材。页面每 1.5 秒检查一次当前 MCP 的工程状态。勾选「跟随 AI」后，AI 调用 `get_canvas` 或 `preview_frame` 时，页面会切到相应画布或动画帧。手动选取素材、画布或拖动帧号会退出跟随，不改变 AI 的预览位置。
2. 选择已有视频或静态图片，点击「加入片段」。也可以点击「导入素材」从本机选择单个不超过 64 MiB 的文件。更大的素材用 `import_asset` 的 `path` 导入。
3. 选择片段后修改开始和结束秒数，前移、后移或移除。图片的开始时间为 0，结束时间是停留秒数，默认 3 秒。填入「每次叠化」设置相邻画面的重叠时长。
4. 在「声音」中点击「添加音轨」，选择素材，指定跳过的开头、在成片中延迟的秒数和音量。点击轨号分别调整。将原声音量调为 0 可以替换原声。叠加后若声音失真，请降低各路音量。
5. 点击「添加字幕」，按成片时间依次输入起止秒数和文字。调整片段顺序或叠化时长后，请复核字幕和音轨的时间。
6. 点击「试看与试听」渲染前 30 秒，最长边 640 像素。试看片不会改写工程或留下成片。「保存剪辑」写入当前工程。「保存并导出」在 `exports/` 生成新文件。

一个工程保存一份剪辑。网页和模型连接同一个 MCP 进程时共享版本号。若有人先保存，旧版本写入会被拒绝。请先记下未保存的修改，再点击「重新载入」。两个独立启动的 MCP 进程没有跨进程锁，请勿同时编辑同一目录。

## 用 MCP 剪辑和添加声音

先用 `export_video` 生成 `original.mp4`，或通过 `import_asset` 导入本地文件。调用 `get_media` 获取当前 `revision`、可用素材和 `processor_available`。下例假设当前版本为 0，已导入的旁白编号为 `ast_001`。将以下数据传给 `set_edit`。

```json
{
  "revision": 0,
  "edit": {
    "clips": [
      {"source": "exports/original.mp4", "start": 0, "end": 4.75},
      {"source": "exports/original.mp4", "start": 4.875, "end": 7.25},
      {"source": "exports/original.mp4", "start": 7.5, "end": 9.875}
    ],
    "audio": {"source": "ast_001", "start": 0, "delay": 0.16, "volume": 1},
    "original_volume": 1,
    "size": [1280, 720]
  }
}
```

保存后用返回的版本号调用 `export_edit`，例如 `{"revision":1,"filename":"friends.mp4"}`。换成 `friends.m4a` 可单独导出混音。素材通过工程编号或 `exports/` 里的文件名引用，需随工程目录一起保留。重新画图后要重新导出素材并更新对应引用。

支持 1～12 段，重叠前合计最多 300 秒。视频省略 `end` 表示取到结尾。每段至少 0.05 秒。剪辑按 30 fps 合成，输出立体声 48 kHz，音量系数为 0～2。画面默认 1280 × 720，宽高可指定 64～1920 之间的偶数，总面积不超过 1920 × 1080。素材按比例居中补边。音轨超出部分会裁掉，较短则保留剩余原声或静音。

## 多轨配音、字幕和叠化

下例对应《窗边的朋友》12 秒版。先用 `export_composition` 导出空房间背景 `room.png`，再用 `export_video` 导出 10 秒动画 `original.mp4`。三个音频编号分别代表旁白和两句回应，需换成实际导入时返回的编号。传给 `set_edit` 前用 `get_media` 核对版本号。

```json
{
  "revision": 1,
  "edit": {
    "clips": [
      {"source": "exports/room.png", "end": 1.5},
      {"source": "exports/original.mp4"},
      {"source": "exports/room.png", "end": 1.5}
    ],
    "crossfade": 0.5,
    "tracks": [
      {"source": "ast_001", "delay": 1.1},
      {"source": "ast_002", "delay": 6.53, "volume": 0.9},
      {"source": "ast_003", "delay": 9.15, "volume": 0.9}
    ],
    "captions": [
      {"start": 0, "end": 1.1, "text": "窗边的朋友"},
      {"start": 1.15, "end": 3.35, "text": "嗨，窗边的小伙伴！"},
      {"start": 3.5, "end": 5.85, "text": "猜猜看，谁会先跳起来？"},
      {"start": 6.48, "end": 8.18, "text": "一起跳！"},
      {"start": 9.15, "end": 10.85, "text": "明天再见！"}
    ]
  }
}
```

- `crossfade` 省略或填 0 为硬切。填 0.1～2 秒，所有相邻片段会等长叠化，原声一起交叉淡入淡出。重叠时长按 30 fps 取最近整帧。首尾片段须长于一次叠化，中间片段须长于两次。上例合计 13 秒，两处各重叠半秒，成片 12 秒。
- 普通剪辑的 `tracks` 最多 4 条，和旧工程的单条 `audio` 二选一。关联镜头另有逐句对白音轨。`start` 从音源开头跳过指定秒数，`delay` 从成片开头计算。各路音量直接相加。样片语音由 Windows 在剪辑前生成，MCP 负责混音。
- `captions` 最多 24 条，每条最多 56 个字符，按成片时间排列，不能重叠。起止时间取最近帧，含起始帧、不含结束帧。支持自动分成两行或指定一个 `\n`。字幕使用内置字体绘制在画面底部，保留工程即可改字重导。无声动画直接导出和单文件转码均不套用这些剪辑设置。
- 没有指定视频片尾时，实际时长在试看或导出时核对。导出失败可按提示缩短叠化、修正时间，再次保存。旧版程序不能完整读取新版剪辑，请保留工程副本。

## 只转换文件格式

用 `convert_media` 传 `{"source":"exports/friends.mp4","filename":"friends.webm"}`，或者在工作台选中素材、填写新文件名，展开「只转换当前素材」。转换单个不超过 300 秒的文件，不改剪辑。无声素材不能直接提取音频。浏览器能否预览某个文件取决于本机解码支持。

| 类别 | 输入 | 输出 |
|---|---|---|
| 视频 | MP4、MOV、M4V、WebM、MKV | MP4、MOV、WebM、MKV |
| 声音 | WAV、MP3、M4A、FLAC、Ogg、Opus 或视频中的音轨 | WAV、MP3、M4A、FLAC |
| 静态片段 | PNG、JPEG、WebP | 通过剪辑导出为视频 |

普通安装时，Python 使用 `imageio-ffmpeg`，npm 使用 `@seankit/ffmpeg` 的平台依赖。安装需要取得相应依赖，运行时在本机处理。请保留 npm 的可选平台包。直接运行 Rust 开发程序时，设置 `STORYSEED_FFMPEG` 为兼容的 FFmpeg 可执行文件绝对路径。无声动画的 `export_video` 独立使用内置编码器。

## 客厅里的问候

在当前项目中调用 `create_composition`。没有项目时先用 `create_project` 创建空项目。

```json
{"name":"窗边招手","starter":"interior","width":1280,"height":720}
```

调用 `set_timeline`，把示例中的 `c1` 替换为实际返回的 `composition_id`。这段动画长 4 秒，人物先抬手，挥动三次，同时眨一次眼睛，然后放下手。

```json
{
  "composition_id": "c1",
  "timeline": {
    "fps": 24,
    "frames": 96,
    "actors": [{
      "id": "guest", "x": 25, "ground": 92, "height": 75,
      "color": "#4E5291",
      "actions": [
        {"kind": "wave", "start": 6, "end": 90, "cycles": 3},
        {"kind": "blink", "start": 31, "end": 34}
      ]
    }]
  }
}
```

| 操作 | MCP 工具 | 参数 |
|---|---|---|
| 看挥手时的样子 | `preview_frame` | `{"composition_id":"c1","frame":42}` |
| 取回完整时间轴 | `get_composition_info` | `{"composition_id":"c1"}` |
| 保存全部画布和时间轴 | `save_project` | `{}` |
| 导出到工程的 exports 目录 | `export_video` | `{"composition_id":"c1","filename":"hello.mp4"}` |

想把三次挥手改成两次，先取回时间轴，找到 `guest` 的 `wave`，把 `cycles` 改为 2，将完整时间轴传回 `set_timeline`。再看第 42 帧和第 95 帧，检查摆动和收尾。满意后重新保存，用新的文件名导出。已有成片不会被覆盖。

[双人样片时间轴](examples/window-friends.json)可以直接作为 `timeline` 传入。它保留了第一稿的三次挥手。测试脚本会重新打开工程，把紫衣人物的第一次挥手改为两次，再导出成片。

## 走近、转身和击掌

先用 1280 × 720 的空白画布试一遍。把下面的对象作为 `set_timeline` 的 `timeline` 传入，另传实际的 `composition_id`。两人从不同方向走近，妹妹点头，姐姐微笑，第 94 帧两人的手掌相接。

```json
{
  "fps": 24, "frames": 120,
  "actors": [
    {"id":"bean","x":24,"height":57,"ground":80,"facing":"right","hat":"#D84946","color":"#72428D",
     "actions":[
       {"kind":"walk","start":6,"end":55,"to":40,"steps":4},
       {"kind":"nod","start":56,"end":72}
     ]},
    {"id":"pine","x":76,"height":65,"ground":80,"facing":"front","mirror":true,"hat":"#E28B29",
     "actions":[
       {"kind":"turn","start":0,"end":12,"facing":"left"},
       {"kind":"walk","start":12,"end":62,"to":59},
       {"kind":"grin","start":64,"end":115}
     ]}
  ],
  "high_fives":[{"actors":["bean","pine"],"start":76,"end":112}],
  "foley":{"step":0.36,"landing":0.50,"clap":0.38}
}
```

- 用 `preview_frame` 检查第 30、62、94 帧。返回的 `anchors` 是运镜之后的像素坐标。两人相对且右侧人物镜像时，两只相接的手都叫 `right_hand`。
- `walk.to` 是终点占画宽的百分比。默认自动选步数。手填 `steps` 时用 2～64，含最后收脚的一步。位移上限是 `(steps - 1) × 人物取景框像素高度 × 0.2`。每步至少留 4 帧且不少于 0.22 秒。鞋底以下至少留出人物取景框高度的 10%。人物会朝行进方向转动，走完后留在终点。
- `facing` 按屏幕方向填 `left`、`front`、`right`。转身和点头各至少 6 帧。转身改变头部和衣襟朝向，保留左右手身份。人物的衣服、帽子和肤色可分别用 `color`、`hat` 和 `skin` 指定。
- 击掌需要两个不同的角色，每个镜头最多 12 次，每次至少 12 帧。先让两人站定，中心间距可从两人平均取景框高度的 0.5 倍开始试。若手臂够不到，调整站位、身高或地面高度。可以边说话边击掌。
- `foley` 可选，`step`、`landing`、`clap` 分别控制脚步、跳跃落地和击掌，取值 0～1，省略为静音。声音由本机按落点生成，重绘时随动作重新计时。音效与镜头一起剪辑，工作台用原声音量控制。收脚后建议留出 0.2 秒余量，镜头结束时会截断尾音。
- 有音效的 `export_video` 会用本地媒体处理器添加 AAC 音轨，配置见上文。没有接触音效时仍可只用内置编码器。合成角色对白和字幕需继续用 `assemble_dialogue` 和 `export_edit`。

完整示例《最小的脚步》包含[六个镜头的台词和表演提示](examples/summit.json)。准备好千问 1.7B 和媒体处理器后，在仓库根目录运行 `python scripts/summit.py <storyseed程序路径> output/my-summit`。使用新目录，生成工程、击掌预览和成片。不同推理环境下录音时长可能有差异。

### 给《最小的脚步》选音

本轮本地交付的 `output/summit-listen.html` 包含影片和 36 条录音，离线即可试听。选一句，按 A、B、C 分别播放，或点「连听三版」。每句的顺序不同。先选喜欢的读法，再点「揭晓成片用音」查看原版，点「回看这句对白」观看原片。选择不会实时改动影片。离开页面前点「下载选音单」，可以只选部分台词。

配套的 `summit-morning-editable.zip` 解压后包含原选音及每句另外两版录音。用下列命令把选音单应用到新目录，路径按实际位置替换。示例假定工程文件位于 `output/summit-morning/project.storyseed`。需要开发版程序、媒体处理器和示例脚本的 Python 依赖，无需再合成语音。

```powershell
python scripts/summit.py zzbuild/release/storyseed.exe output/second-cut --source output/summit-morning --choices "最小的脚步-选音单.json"
```

脚本按原工程核对台词、角色和录音编号，重绘换了录音的镜头，导出 `output/second-cut/exports/summit.mp4`。原工程保留，目标目录必须尚未存在。页面和选音单适用于本片配套的三版录音工程。仅执行默认示例会生成每句选定的一版，无法使用其他录音的编号。

自行制作整套试听素材时，给示例加上 `--all-takes`。有缓存时复用相同录音，否则会在本地合成 36 条录音，耗时比默认示例长。第二个命令读取工程、成片和封面，将它们与候选声音一起嵌入独立页面。这个页面包含所有候选声音，请按完整素材保管。

```powershell
python scripts/summit.py zzbuild/release/storyseed.exe output/new-summit --all-takes
python scripts/summit-listen.py output/new-summit output/new-listen.html
```

## 排动作时的规则

- 帧号从 0 开始，包含 `start`，不包含 `end`。总帧数除以 `fps` 得到秒数。支持每秒 12～30 帧，最长 30 秒。
- 画布两边均须为 320～1920 的偶数，面积不超过 1920 × 1080。透明背景在视频中合成到白底。
- 每位人物使用独立的 `id`。按数组顺序从后往前画，人物之间不会自动避让。`x` 为水平中心占画宽的百分比，`ground` 为鞋底距顶端占画高的百分比，`height` 为人物正方形取景框占画高的百分比。取景框至少 64 像素，跳跃时要为头顶和下蹲留空间。`mirror:true` 可水平翻转。
- 每位人物最多 32 个动作。同一人物的身体动作（行走、转身、击掌、挥手、跳跃）互斥。眨眼和惊讶共用一条轨道，`grin` 和 `worried` 共用另一条，各需至少 3 帧的笑容或担心表情。点头单独计时。不同轨道可重叠。挥手次数为 1～8，至少留出 `12 + 8 × cycles` 帧。跳跃至少 12 帧。
- `get_canvas` 与静态导出仍然只显示背景。时间轴独立于绘画撤销记录。替换前可保留上一稿的时间轴，传回即可恢复。清除时调用 `set_timeline` 并传 `{"composition_id":"c1","clear":true}`。
- 每张画布对应一个镜头，可通过剪辑组合多个镜头。导出目录需要支持硬链接。请用支持时间轴的新版开发程序重开工程，旧版程序保存时可能丢失动画信息。
