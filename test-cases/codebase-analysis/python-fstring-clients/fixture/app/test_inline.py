from fastapi.testclient import TestClient

def test_request(app, uid):
    TestClient(app).get(f"/users/{uid}/edit")
