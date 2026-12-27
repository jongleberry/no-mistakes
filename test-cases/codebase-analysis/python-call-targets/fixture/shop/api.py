from fastapi import FastAPI as Server

app: Server = Server()


alias = app


@alias.patch("/items/{id}")
def update(id: int):
    return id
