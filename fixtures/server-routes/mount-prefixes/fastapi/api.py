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
app.include_router(outer, prefix="/root")

dyn_own = APIRouter(prefix=dyn_prefix)


@dyn_own.get("/own")
def own():
    return []


app.include_router(dyn_own, prefix="/v1")
app.include_router(get_router(), prefix="/v1")

unfollowed = APIRouter(prefix="/u")


@unfollowed.get("/pass")
def passed():
    return []


pass_elsewhere(unfollowed)

cyc_a = APIRouter(prefix="/ca")
cyc_b = APIRouter(prefix="/cb")


@cyc_a.get("/loop")
def loop():
    return []


cyc_a.include_router(cyc_b)
cyc_b.include_router(cyc_a)

mixed = APIRouter(prefix="/mixed")


@mixed.get("/both")
def mixed_both():
    return []


app.include_router(mixed, prefix="/v1")
app.include_router(mixed, prefix=dyn_prefix)

make_app().include_router(make_router(), prefix="/unknown")
