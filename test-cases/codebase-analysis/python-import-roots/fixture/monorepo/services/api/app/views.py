from acme_core.money import fmt
from celery import Celery

from settings import CURRENCY

queue = Celery("api")


def view():
    return fmt(100) + CURRENCY
