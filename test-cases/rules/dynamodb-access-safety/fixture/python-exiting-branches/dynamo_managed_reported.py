import contextlib
import boto3

client = boto3.client("dynamodb")


def lookup(cache, key):
    with contextlib.suppress(KeyError):
        return cache[key]
    client.scan()


def fetch(cache, key):
    with contextlib.suppress(KeyError):
        return cache.pop(key)
    client.scan()


def refresh(cache, key):
    with contextlib.suppress(KeyError):
        cache.pop(key)
        return
    client.scan()


def stop(cache, keys):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            break
        client.scan()


def retry(cache, keys):
    for key in keys:
        with contextlib.suppress(KeyError):
            cache.pop(key)
            continue
        client.scan()


async def async_lookup(cache, key, manager):
    async with manager:
        return await cache.fetch(key)
    client.scan()


def replace(cache, key, local):
    target = local
    with contextlib.suppress(KeyError):
        cache.pop(key)
        target = client
        return cache[key]
    target.scan()


def nested(cache, key, manager):
    with contextlib.suppress(KeyError):
        with manager:
            return cache[key]
    client.scan()


def poll(cache, key):
    with contextlib.suppress(KeyError):
        while True:
            cache.pop(key)
    client.scan()


def bare(cache, key):
    with contextlib.suppress(KeyError):
        return
    client.scan()


def constant(cache, key):
    with contextlib.suppress(KeyError):
        return 0
    client.scan()


def name(cache, key):
    with contextlib.suppress(KeyError):
        return key
    client.scan()


def idle(cache, key):
    with contextlib.suppress(KeyError):
        while True:
            pass
    client.scan()


def attribute(cache, key):
    with contextlib.suppress(KeyError):
        return cache.value
    client.scan()
