from pathlib import Path


def test_client():
    assert Path(__file__).with_name("django_dynamic.js").read_text()
