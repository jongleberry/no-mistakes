from flask import Flask

app = Flask(__name__)


@app.route("/flask/plain/<uuid:id>/edit")
@app.route("/flask/plain/<uuid:id>")
@app.route("/flask/prefix/v-<uuid:id>/edit")
@app.route("/flask/prefix/v-<uuid:id>")
@app.route("/flask/suffix/<uuid:id>.json/edit")
@app.route("/flask/suffix/<uuid:id>.json")
def flask_view(id):
    return id
