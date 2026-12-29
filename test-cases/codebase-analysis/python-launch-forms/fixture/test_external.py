import subprocess
import sys


def test_external():
    subprocess.run([sys.executable, "-m", "pip", "--version"], check=False)
    subprocess.run([sys.executable, "-m", "pytest", "--version"], check=False)
