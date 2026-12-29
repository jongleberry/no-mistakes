def test_replaced():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            url = "/lanterns/1/edit"
            continue
        finally:
            break
    else:
        httpx.get(url)
