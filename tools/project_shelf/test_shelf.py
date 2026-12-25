import os
from pathlib import Path
import shutil
import tempfile
import unittest

from shelf import capture, checkout, engine, entry, gallery, inventory, named_parts, records


class ProjectShelfTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.lib = self.root / "library"
        self.binary = os.getenv("STORYSEED_BIN", "storyseed")

    def test_ranges(self):
        pages = [{"composition_id": "a", "command_count": 2}]
        for span in ["a:0-1", "a:2-1", "a:1-3", "b:1-1"]:
            with self.assertRaises(ValueError):
                named_parts(["eye=" + span], pages)

    def test_portable_history(self):
        with engine(self.binary) as call:
            call("create_project", parent_dir=str(self.root), project_name="work")
            page = call("create_composition", name="pen", width=200, height=200)
            cid = page["composition_id"]
            call("draw_curves", composition_id=cid, strokes=[dict(points=[[10,10],[50,50]])])
            call("save_project")
        work = self.root / "work"
        (work / "assets" / "test.bin").write_bytes(b"test")
        before = inventory(work)
        key = capture(self.lib, work, "<a>", ["test"], None, "", self.binary, [f"line={cid}:1-1"])
        self.assertEqual(before, inventory(work))
        gallery(self.lib)
        self.assertIn("&lt;a&gt;", (self.lib / "index.html").read_text(encoding="utf8"))
        moved = self.root / "moved"
        shutil.copytree(self.lib, moved)
        row, = records(moved, "LINE")
        self.assertEqual(row["id"], key)
        clone = checkout(moved, key, self.root / "clone")
        self.assertEqual(inventory(clone), before)
        with self.assertRaises(ValueError):
            checkout(moved, key, work)
        with engine(self.binary) as call:
            call("open_project", project_root=str(clone))
            page = call("get_composition_info", composition_id=cid)
            self.assertEqual(page["command_count"], 1)
            call("review_drawing", **row["parts"]["line"], center=[70,70],
                 revision=page["revision"], apply=True)
            call("save_project")
        edited = capture(moved, clone, "edit", [], key, "", self.binary)
        self.assertEqual(entry(moved, edited)["parent"], key)
        self.assertNotEqual(entry(moved, edited)["pages"][0]["sha256"], row["pages"][0]["sha256"])
        self.assertEqual(inventory(moved / key / "source"), before)
        (moved / key / "source/assets/test.bin").write_bytes(b"damaged")
        with self.assertRaises(ValueError):
            checkout(moved, key, self.root / "damaged")
        self.assertFalse((self.root / "damaged").exists())


if __name__ == "__main__":
    unittest.main()
