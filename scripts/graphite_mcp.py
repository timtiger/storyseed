"""Optional stdio companion. The caller can specify composition, never executable or paths."""
import argparse
from pathlib import Path
from typing import Annotated, Any, Literal
from uuid import uuid4

import cv2 as cv
from mcp.server.fastmcp import FastMCP
from pydantic import Field

from graphite_create import create

Fruits = Annotated[list[Literal['pear', 'apple', 'plum']], Field(min_length=1, max_length=3)]


def server(binary, root):
    app = FastMCP('StorySeed Graphite')

    @app.tool()
    def compose_graphite(fruits: Fruits, light: Literal['left', 'right'] = 'left',
                         finish: Literal['shaded', 'line'] = 'shaded') -> dict[str, Any]:
        """画一张可编辑的铅笔静物。fruits 从左到右写 1–3 个水果，梨 pear、苹果 apple、李子 plum。
        light 是光源方向，finish 可选明暗稿 shaded 或线稿 line。自动试画，返回新工程和图片路径。
        """
        return create(binary, root / uuid4().hex, fruits=fruits, light=light, finish=finish)

    return app


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('root', type=Path)
    args = parser.parse_args()
    cv.setNumThreads(3)
    server(args.binary.resolve(strict=True), args.root.resolve()).run()
