from factory import make_app

app = make_app()
PATH = "/users"


@app.get(PATH)
def users():
    pass
