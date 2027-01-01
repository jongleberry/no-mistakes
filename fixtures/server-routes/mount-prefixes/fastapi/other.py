from fastapi import APIRouter

router = APIRouter(prefix="/other")


@router.get("/bins")
def bins():
    return []
