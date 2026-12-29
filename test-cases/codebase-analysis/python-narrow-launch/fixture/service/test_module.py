import subprocess
import sys


def test_module():
    subprocess.run([sys.executable, "-m", "jobs.total"], cwd="tools")
