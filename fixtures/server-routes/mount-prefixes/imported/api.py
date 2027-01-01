from fastapi import FastAPI
from users import router
import users as views

app = FastAPI()


@router.get("/items")
def items():
    pass


@views.router.post("/items")
def create():
    pass


app.include_router(router, prefix="/api")
