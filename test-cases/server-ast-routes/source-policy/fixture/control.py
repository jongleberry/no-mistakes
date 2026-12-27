from fastapi import FastAPI

app = FastAPI()


@app.get("/control")
def handler():
    return {}
