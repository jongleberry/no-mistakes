def test_nested_loop():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            continue
        finally:
            for item in [1]:
                break
            url = "/lanterns/1/edit"
    else:
        httpx.get(url)
