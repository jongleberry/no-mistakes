import subprocess


def test_other():
    assert subprocess.check_output(["echo", "-m", "price"]).strip() == b"-m price"


def test_argument_after_code():
    import sys

    subprocess.run([sys.executable, "-u", "-c", "pass", "-m", "price"], check=True)
