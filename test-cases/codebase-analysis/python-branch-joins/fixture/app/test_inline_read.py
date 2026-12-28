from pathlib import Path
def test_inline_read():
    Path(__file__).with_name("data.json").read_text()


def test_control():
    import requests

    requests.get("/control")
