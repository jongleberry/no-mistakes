class Cache:
    """Not a database pool, unlike the ones asyncpg makes."""

    def __init__(self, lock):
        self.lock = lock

    def get(self, key):
        with self.lock.acquire():
            return key


async def guarded(lock, work):
    await lock.acquire()
    try:
        return await work()
    finally:
        lock.release()
