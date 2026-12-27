from celery import group
import logging
from app.conf import debug

if debug:
    logger = logging.getLogger("app")


def dispatch(tasks):
    job = group(tasks)
    job.apply_async()
    obj = group(tasks)
    obj.delay()


batch = group([])
batch.apply_async()

try:
    audit = logging.getLogger("audit")
except ValueError:
    pass

prior = logging.getLogger("prior")
updates = [(prior := item) for item in []]
