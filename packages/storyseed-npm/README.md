# StorySeed

Run the free, open-source StorySeed drawing engine as a local MCP server over standard input and output.
Requires Node.js 18+ and Windows x64, Linux x64 (glibc 2.39+) or macOS 11+ on Apple Silicon.
All three native engines are bundled. No Python installation is required.

Add this entry to your MCP client configuration.

```json
{
  "mcpServers": {
    "storyseed": { "command": "npx", "args": ["-y", "storyseed"] }
  }
}
```
