from pathlib import Path


def test_client():
    assert Path(__file__).with_name("flask_dynamic.ts").read_text()
