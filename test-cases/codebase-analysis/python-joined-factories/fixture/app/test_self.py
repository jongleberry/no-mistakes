class TestClient:
    def test_self(self, flag):
        import httpx

        if flag:
            httpx = make_stub()
        self.client = httpx.Client(base_url="http://localhost")
        self.client.get("/users/1/edit")
