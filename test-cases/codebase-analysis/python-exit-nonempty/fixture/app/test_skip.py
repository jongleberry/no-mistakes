def test_skip(flag):
    import httpx

    url = "/lanterns/1/edit"
    for item in [1]:
        if flag:
            continue
        url = "/other"
    else:
        httpx.get(url)
