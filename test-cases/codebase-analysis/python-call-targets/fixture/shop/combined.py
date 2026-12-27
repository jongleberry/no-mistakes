from fastapi import APIRouter
from shop.catalog import storefront

router = APIRouter()


@router.get("/groups")
def groups():
    return []


@storefront.patch("/catalog")
def catalog():
    return {}
