# Repository size

Keep generated studies, models, raw footage, trial projects and private plans under `output/` or outside the checkout. Keep reproducible recipes and a small selection of finished previews in Git. Replace older examples when possible. Stage a new ignored showcase file individually with `git add -f -- path` after review.

Run `python scripts/check-repo-size.py` on staged changes. To enable it for each commit in a clone without existing hooks, run `git config --local core.hooksPath .githooks`. If you already use hooks, add the check to your existing pre-commit hook. CI also checks the resulting tree on main and pull requests.

Changed files over 1 MiB trigger a warning. Files over 5 MiB fail unless a maintainer reviews and adds the exact (path, Git blob ID) tuple printed by the check to `APPROVED`. The 15 MiB total is a warning. Git history is excluded from this total.

## Archived previews

The graphite studies and starter variants link to PNGs at commit `2273bb4`. Before running historical comparison scripts offline, use a full clone and run `python scripts/restore-previews.py`. Existing files are skipped. Restored images remain ignored. JSON recipes, standard starter previews and website assets stay in the tree.
