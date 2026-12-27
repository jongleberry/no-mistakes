import mock
from unittest.mock import patch
from fastapi import FastAPI
from other import router


@patch("shop.clock.now")
@mock.patch("shop.clock.now")
@router.patch("/items")
def test_decorators():
    pass


app = FastAPI()


@app.patch("shop.clock.now")
def not_a_path():
    pass


app = router


@app.patch("/items")
def shadowed():
    pass
