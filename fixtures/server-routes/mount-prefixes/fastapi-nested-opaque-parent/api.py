import inner
from fastapi import APIRouter

router = APIRouter()
router.include_router(inner.router, prefix="/api")
