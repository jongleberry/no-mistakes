import api
from fastapi import FastAPI

app = FastAPI()
prefix = input()
app.include_router(api.router, prefix=prefix)
