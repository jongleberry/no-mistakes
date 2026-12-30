import users
from fastapi import APIRouter

router = APIRouter()
router.include_router(users.router, prefix="/api")
users.router.include_router(router)
