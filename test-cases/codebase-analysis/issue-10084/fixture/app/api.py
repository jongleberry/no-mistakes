from fastapi import FastAPI

app = FastAPI()
PREFIX = "/v1"
ROUTE = PREFIX + "/users"


@app.get(ROUTE)
def users():
    return []


@app.get(PREFIX + "/teams")
def teams():
    return []
