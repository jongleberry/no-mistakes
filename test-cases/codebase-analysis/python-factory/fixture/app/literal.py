from app.factory import make_app

app = make_app()
PATH = "/users"


@app.get("/users")
def users():
    pass
