from fastapi import APIRouter

router = APIRouter(prefix="/shop")


@router.get("/bins")
def bins():
    return []


if optional:
    from extras import *
