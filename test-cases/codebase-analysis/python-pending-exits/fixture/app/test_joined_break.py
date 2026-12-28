def test_joined_break(flag):
    import httpx

    url = "/lanterns/1/edit"
    for item in [1]:
        if flag:
            url = "/other"
        break
    httpx.get(url)
