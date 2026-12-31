from fastapi import FastAPI
from api import router as shop

app = FastAPI()
app.include_router(shop, prefix="/v1")
