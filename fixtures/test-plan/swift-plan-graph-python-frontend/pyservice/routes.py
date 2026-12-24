from fastapi import FastAPI

api = FastAPI()

@api.get("/api/items/{item_id}")
def item(item_id: str):
    return {"id": item_id}

@api.get("/api/other/{other_id}")
def other(other_id: str):
    return {"id": other_id}
