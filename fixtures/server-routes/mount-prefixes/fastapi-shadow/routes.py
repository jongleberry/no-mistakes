from fastapi import APIRouter, FastAPI


def make_router(prefix="/items"):
    router = APIRouter(prefix=prefix)

    @router.get("/{item_id}")
    def read(item_id: int):
        return item_id

    return router


router = APIRouter(prefix="/plain")


@router.get("/ping")
def ping():
    return "ok"


def outer():
    app = FastAPI()

    def inner(app):
        app.include_router(router, prefix="/inner")

    def inner_router(router):
        app.include_router(router, prefix="/p")

    return inner, inner_router
