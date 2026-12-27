from fastapi import FastAPI

app = FastAPI()


@app.get("/listed")
def handler():
    return {}
