from fastapi import APIRouter

router = APIRouter()


@router.get("/known")
def index():
    return []
