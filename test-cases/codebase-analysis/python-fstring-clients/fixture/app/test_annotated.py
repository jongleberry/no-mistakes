from starlette.testclient import TestClient

def test_request(app, i):
    c: TestClient = TestClient(app)
    c.get(f"/users/{i}/edit")
