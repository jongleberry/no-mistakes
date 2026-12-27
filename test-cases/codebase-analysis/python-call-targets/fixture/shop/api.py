from fastapi import FastAPI as Server

app = Server()


@app.patch("/items/{id}")
def update(id: int):
    return id
