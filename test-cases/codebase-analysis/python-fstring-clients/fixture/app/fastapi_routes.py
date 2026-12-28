from fastapi import FastAPI

app = FastAPI()

@app.get("/profiles/{uid}")
def profile(uid):
    return uid
