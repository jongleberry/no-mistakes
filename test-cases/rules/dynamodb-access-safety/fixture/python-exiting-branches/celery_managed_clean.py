import contextlib
from celery import shared_task
from django.db.transaction import atomic


@shared_task
def publish_update():
    return None


@atomic
def lookup(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache[key]
    local.delay()


@atomic
def fetch(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache.pop(key)
    local.delay()


@atomic
def refresh(cache, key, local):
    with contextlib.suppress(KeyError):
        cache.pop(key)
        return
    local.delay()


@atomic
def stop(cache, keys, local):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            break
        local.delay()


@atomic
def retry(cache, keys, local):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            continue
        local.delay()


@atomic
async def async_lookup(cache, key, manager, local):
    async with manager:
        return await cache.fetch(key)
    local.delay()


@atomic
def replace(cache, key, local):
    target = local
    with contextlib.suppress(KeyError):
        cache.pop(key)
        target = local
        return cache[key]
    target.delay()


@atomic
def nested(cache, key, manager, local):
    with contextlib.suppress(KeyError):
        with manager:
            return cache[key]
    local.delay()


@atomic
def poll(cache, key, local):
    with contextlib.suppress(KeyError):
        while True:
            cache.pop(key)
    local.delay()


@atomic
def bare(cache, key, local):
    with contextlib.suppress(KeyError):
        return
    local.delay()


@atomic
def constant(cache, key, local):
    with contextlib.suppress(KeyError):
        return 0
    local.delay()


@atomic
def name(cache, key, local):
    with contextlib.suppress(KeyError):
        return key
    local.delay()


@atomic
def idle(cache, key, local):
    with contextlib.suppress(KeyError):
        while True:
            pass
    local.delay()


@atomic
def attribute(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache.value
    local.delay()
