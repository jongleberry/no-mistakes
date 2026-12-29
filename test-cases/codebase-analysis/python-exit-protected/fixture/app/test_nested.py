def test_nested(flag):
    import httpx
    from contextlib import nullcontext

    url = "/other"
    try:
        with nullcontext():
            if flag:
                url = "/lanterns/1/edit"
                return
    finally:
        httpx.get(url)
