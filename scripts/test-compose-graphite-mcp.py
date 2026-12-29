"""End-to-end stdio check in the optional MCP environment."""
import argparse
import asyncio
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def check(binary, root):
    command = StdioServerParameters(command=sys.executable, args=[
        str(Path(__file__).with_name('graphite_mcp.py')), str(binary), str(root)])
    async with stdio_client(command) as streams, ClientSession(*streams) as session:
        await session.initialize()
        tools = (await session.list_tools()).tools
        assert [tool.name for tool in tools] == ['compose_graphite']
        assert tools[0].inputSchema['required'] == ['fruits']
        existing = set(root.iterdir())
        for invalid in ([], ['peach'], ['pear'] * 4):
            reply = await session.call_tool('compose_graphite', dict(fruits=invalid))
            assert reply.isError
        assert set(root.iterdir()) == existing
        # 一颗苹果和一只梨，光从右上方照过来。
        spec = dict(fruits=['apple', 'pear'], light='right')
        result = await session.call_tool('compose_graphite', spec)
        assert not result.isError, str(result)[:450]
        data = result.structuredContent
        assert Path(data['image']).is_file()
        assert Path(data['project']).resolve().is_relative_to(root.resolve())
        run = json.loads(Path(data['record']).read_text(encoding='utf8'))
        assert run['source'] == dict(kind='still-life@1', **spec)
        assert run['finish'] == 'shaded'
        print(json.dumps(data, ensure_ascii=False))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('binary', type=Path)
    parser.add_argument('--keep-in', type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        root = args.keep_in or Path(tmp)
        root.mkdir(parents=True, exist_ok=True)
        asyncio.run(check(args.binary, root))
