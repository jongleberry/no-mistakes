def select(tag):
    match tag:
        case "catalog":
            class Catalog:
                def load(self, dsn):
                    from psycopg import connect
                    connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 55")
        case _:
            def fallback(dsn):
                from psycopg import connect
                connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 56")
