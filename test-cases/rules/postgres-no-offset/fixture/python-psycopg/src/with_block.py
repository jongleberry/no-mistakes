def managed(manager):
    with manager:
        class Loader:
            def load(self, dsn):
                from psycopg import connect
                connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 48")


async def managed_async(manager):
    async with manager:
        def load(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 49")
