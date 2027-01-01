from fastapi import APIRouter

items = APIRouter(prefix="/items")


@items.get("/bins")
def list_bins():
    return []


def register(app):
    app.include_router(items, prefix="/v2")
