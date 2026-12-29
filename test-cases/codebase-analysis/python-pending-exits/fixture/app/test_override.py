def test_override():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            continue
        finally:
            url = "/lanterns/1/edit"
    else:
        httpx.get(url)
