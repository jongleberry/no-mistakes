def test_break(flag):
    import httpx
    from pathlib import Path

    url = "/lanterns/1/edit"

    for item in [1]:
        break
        (Path(__file__).parent / "lantern.txt").read_text()
        httpx.get(url)
