from fastapi import FastAPI
from app import known
from app.pick import pick

app = FastAPI()
app.include_router(pick("router"), prefix="/api")
app.include_router(known.router, prefix="/fixed")
