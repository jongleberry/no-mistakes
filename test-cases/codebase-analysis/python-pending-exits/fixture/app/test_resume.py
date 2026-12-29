def test_resume():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            break
        finally:
            url = "/lanterns/1/edit"
            continue
    else:
        httpx.get(url)
