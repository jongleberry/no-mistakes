"""Expand the saved valueFlowExclude performance input outside test code."""
import pathlib
import shutil
import subprocess
import sys

source = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]).resolve()
root.mkdir()
(root / 'src').mkdir()
shutil.copy(source / 'flow.yml', root / 'flow.yml')
shutil.copy(source / 'skip.yml', root / 'skip.yml')
(root / 'src/app.mts').write_text(
    'export class UsedError extends Error {} new UsedError();\n')
with (root / 'src/vendor.min.js').open('w') as bundle:
    for index in range(52000):
        bundle.write(f'function f{index}(a){{return a.map(b=>b.x+1)}}')
    bundle.write('\n')
subprocess.run(['git', 'init', '-q', str(root)], check=True)
