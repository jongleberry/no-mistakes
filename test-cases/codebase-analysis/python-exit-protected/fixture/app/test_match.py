def test_match(flag):
    import httpx

    url = "/other"
    try:
        match flag:
            case True:
                url = "/lanterns/1/edit"
                return
    finally:
        httpx.get(url)
