from myapp import app

def test_request(app, uid):
    app.test_client().get(f"/items/{uid}")
