from fastapi import APIRouter, FastAPI

app = FastAPI()
router = APIRouter(**options)
other = APIRouter()

@router.get("/one")
def first(): ...

@other.get("/two")
def second(): ...

app.include_router(router)
app.include_router(other, **options)
app.include_router(other, prefix="/known", **options)
