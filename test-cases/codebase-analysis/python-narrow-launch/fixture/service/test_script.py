import subprocess
import sys


def test_script():
    subprocess.run([sys.executable, "jobs/total.py"], cwd="tools")
