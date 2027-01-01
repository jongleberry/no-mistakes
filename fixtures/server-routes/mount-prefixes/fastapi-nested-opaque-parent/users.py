from fastapi import APIRouter

router = APIRouter()


@router.get("/users")
def index():
    return []
