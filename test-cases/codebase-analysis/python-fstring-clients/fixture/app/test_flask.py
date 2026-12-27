from flask import Flask

app = Flask(__name__)

def test_flask(uid):
    browser = app.test_client()
    browser.get(f"/items/{uid}")
