import json
from email.utils import parseaddr

import pytest
import redis
from sqlalchemy.orm import Session
from stripe.error import StripeError


def test_libraries():
    assert parseaddr("ada@example.com")[1] == json.loads('"ada@example.com"')
    assert redis.Redis and Session
    with pytest.raises(StripeError):
        raise StripeError
