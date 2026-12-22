import contextlib
from celery import shared_task
from django.db.transaction import atomic


@shared_task
def publish_update():
    return None


@atomic
def lookup(cache, key):
    with contextlib.suppress(KeyError):
        return cache[key]
    publish_update.delay()


@atomic
def fetch(cache, key):
    with contextlib.suppress(KeyError):
        return cache.pop(key)
    publish_update.delay()


@atomic
def refresh(cache, key):
    with contextlib.suppress(KeyError):
        cache.pop(key)
        return
    publish_update.delay()


@atomic
def stop(cache, keys):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            break
        publish_update.delay()


@atomic
def retry(cache, keys):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            continue
        publish_update.delay()


@atomic
async def async_lookup(cache, key, manager):
    async with manager:
        return await cache.fetch(key)
    publish_update.delay()


@atomic
def replace(cache, key, local):
    target = local
    with contextlib.suppress(KeyError):
        cache.pop(key)
        target = publish_update
        return cache[key]
    target.delay()


@atomic
def nested(cache, key, manager):
    with contextlib.suppress(KeyError):
        with manager:
            return cache[key]
    publish_update.delay()


@atomic
def poll(cache, key):
    with contextlib.suppress(KeyError):
        while True:
            cache.pop(key)
    publish_update.delay()


@atomic
def bare(cache, key):
    with contextlib.suppress(KeyError):
        return
    publish_update.delay()


@atomic
def constant(cache, key):
    with contextlib.suppress(KeyError):
        return 0
    publish_update.delay()


@atomic
def name(cache, key):
    with contextlib.suppress(KeyError):
        return key
    publish_update.delay()


@atomic
def idle(cache, key):
    with contextlib.suppress(KeyError):
        while True:
            pass
    publish_update.delay()


@atomic
def attribute(cache, key):
    with contextlib.suppress(KeyError):
        return cache.value
    publish_update.delay()
