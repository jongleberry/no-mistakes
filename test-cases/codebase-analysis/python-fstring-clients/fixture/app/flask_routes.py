from flask import Flask

app = Flask(__name__)

@app.get("/items/<uid>")
def item(uid):
    return uid
