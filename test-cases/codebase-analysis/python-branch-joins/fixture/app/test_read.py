def test_read():
    try:
        import pathlib
    finally:
        pass
    pathlib.Path(__file__).with_name("data.json").read_text()


def test_control():
    import requests

    requests.get("/control")
