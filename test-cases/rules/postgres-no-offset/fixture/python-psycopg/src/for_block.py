def enumerate_rows(rows):
    for row in rows:
        def fetch(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 50")
    else:
        def fallback(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 51")


async def stream(rows):
    async for row in rows:
        class StreamLoader:
            def load(self, dsn):
                from psycopg import connect
                connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 52")
