# StorySeed

[Feedback / 使用反馈](https://github.com/timtiger/storyseed/issues/new/choose) · Even if setup failed, tell us what you tried and what happened. Issues are public. Omit secrets, local paths, Studio URLs, artwork and full logs.

Run the free, open-source StorySeed drawing engine as a local MCP server over standard input and output.
Requires Node.js 18+ and Windows x64, Linux x64 (glibc 2.39+) or macOS 11+ on Apple Silicon.
All three native engines are bundled. Drawing, video editing and playback of existing dialogue work without Python.

[Animation and voice guide](https://github.com/timtiger/storyseed/blob/main/docs/video.md) · Generating new dialogue locally requires Python 3.12, pip and a separate voice model. Run `storyseed voices status` to check installed models.
Silent MP4 export runs offline with the built-in H.264 encoder. No FFmpeg installation or first-run codec download is required. See `VIDEO-LICENSES.txt` in the package.

For sound, editing and conversion, npm installs the FFmpeg executable for your platform through `@seankit/ffmpeg`. Keep optional dependencies enabled. Processing runs locally. Check `get_media` for `processor_available`. If needed, set `STORYSEED_FFMPEG` to the absolute path of a compatible FFmpeg executable. Call `open_studio` only when you want a private local review and editing page. Keep its URL private and use `close_studio` to turn it off.

Add this entry to your MCP client configuration.

```json
{
  "mcpServers": {
    "storyseed": { "command": "npx", "args": ["-y", "storyseed"] }
  }
}
```
