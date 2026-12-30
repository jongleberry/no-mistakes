from fastapi import FastAPI
from users import router as catalog
import users as views

app = FastAPI()
app.include_router(catalog, prefix="/api")
register(views.router)
register(router=catalog)
