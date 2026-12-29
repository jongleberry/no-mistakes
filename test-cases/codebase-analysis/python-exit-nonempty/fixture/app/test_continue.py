def test_continue(flag):
    import httpx

    url = "/lanterns/1/edit"
    for item in [1]:
        if flag:
            url = "/other"
            continue
    else:
        httpx.get(url)
