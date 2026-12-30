from fastapi import APIRouter, FastAPI

dyn_prefix = input()
app = FastAPI()

router = APIRouter(prefix="/shop")


@router.get("/bins")
def bins():
    return []


app.include_router(router, prefix="/v1")

dual = APIRouter(prefix="/dual")


@dual.get("/items")
def items():
    return []


app.include_router(dual, prefix="/v1")
app.include_router(dual, prefix="/v2")

dyn_router = APIRouter(prefix="/dyn")


@dyn_router.get("/computed")
def computed():
    return []


app.include_router(dyn_router, prefix=dyn_prefix)

orphan = APIRouter(prefix="/orphan")


@orphan.get("/alone")
def alone():
    return []


outer = APIRouter(prefix="/outer")
inner = APIRouter(prefix="/nested")


@inner.get("/leaf")
def leaf():
    return []


outer.include_router(inner, prefix="/sub")
