from fastapi import FastAPI
from public import catalog as shop

app = FastAPI()
app.include_router(shop, prefix="/v1")
