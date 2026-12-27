from app.app_mod import app

PATH = "/users"


@app.get(PATH)
def users():
    pass


@app.get("/lit")
def literal():
    pass
