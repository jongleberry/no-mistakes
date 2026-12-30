from fastapi import FastAPI
from pick import pick

app = FastAPI()
app.include_router(pick("router"), prefix="/root")
