import contextlib
import boto3

client = boto3.client("dynamodb")


def lookup(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache[key]
    local.scan()


def fetch(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache.pop(key)
    local.scan()


def refresh(cache, key, local):
    with contextlib.suppress(KeyError):
        cache.pop(key)
        return
    local.scan()


def stop(cache, keys, local):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            break
        local.scan()


def retry(cache, keys, local):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            continue
        local.scan()


async def async_lookup(cache, key, manager, local):
    async with manager:
        return await cache.fetch(key)
    local.scan()


def replace(cache, key, local):
    target = local
    with contextlib.suppress(KeyError):
        cache.pop(key)
        target = local
        return cache[key]
    target.scan()


def nested(cache, key, manager, local):
    with contextlib.suppress(KeyError):
        with manager:
            return cache[key]
    local.scan()


def poll(cache, key, local):
    with contextlib.suppress(KeyError):
        while True:
            cache.pop(key)
    local.scan()


def bare(cache, key, local):
    with contextlib.suppress(KeyError):
        return
    local.scan()


def constant(cache, key, local):
    with contextlib.suppress(KeyError):
        return 0
    local.scan()


def name(cache, key, local):
    with contextlib.suppress(KeyError):
        return key
    local.scan()


def idle(cache, key, local):
    with contextlib.suppress(KeyError):
        while True:
            pass
    local.scan()


def attribute(cache, key, local):
    with contextlib.suppress(KeyError):
        return cache.value
    local.scan()
