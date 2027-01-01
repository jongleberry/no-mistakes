from fastapi import APIRouter, FastAPI

app = FastAPI()
router = APIRouter()


@router.get("/items")
def items():
    pass


app.include_router(router, prefix="/api")
