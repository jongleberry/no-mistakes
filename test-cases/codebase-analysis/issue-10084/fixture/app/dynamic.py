from fastapi import APIRouter

router = APIRouter()


@router.get(read_path())
def dynamic():
    return []

PREFIX = "/stale"
PREFIX = read_path()


@router.get(PREFIX + "/other")
def rebound():
    return []
