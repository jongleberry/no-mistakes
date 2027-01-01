import inner
from fastapi import APIRouter

prefix = input()
router = APIRouter(prefix=prefix)
router.include_router(inner.router, prefix="/api")
