def test_joined(flag):
    import httpx

    url = "/lanterns/1/edit"
    for item in [1]:
        if flag:
            url = "/other"
    else:
        httpx.get(url)
