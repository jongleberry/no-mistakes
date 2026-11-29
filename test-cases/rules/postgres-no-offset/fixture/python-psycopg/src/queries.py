def load(dsn, dynamic, other):
    from psycopg import connect as open_db

    with open_db(dsn) as connection:
        cursor = connection.cursor()
        cursor.execute("""
            SELECT *
            FROM accounts
            OFFSET 2
        """)
        connection.execute(query="SELECT email FROM accounts LIMIT 10")
        connection.execute(dynamic)
        connection.execute("SELECT email FROM accounts WHERE id::text = 'a' LIMIT 10")
        other.execute("SELECT * FROM accounts OFFSET 3")
        cursor = other
        cursor.execute("SELECT * FROM accounts OFFSET 4")


def from_module(dsn):
    import psycopg as db

    db.connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 2").fetchall()


class Catalog:
    def load(self, dsn):
        from psycopg import connect

        connection = connect(dsn)
        connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 5")
        with connection.cursor() as cursor, connection.transaction() as transaction:
            cursor.execute("SELECT email FROM accounts LIMIT 10 OFFSET 6")
            connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 7")
            transaction.execute("SELECT email FROM accounts LIMIT 10 OFFSET 8")


def nested_arguments(dsn, materialize):
    from psycopg import Connection, connect

    connection: Connection = connect(dsn)
    materialize(
        connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 9"),
        rows=connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 10"),
    )


async def expression_shapes(dsn, fallback):
    from psycopg import connect

    connection = connect(dsn)
    sql = fallback()
    [connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 11")]
    (connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 12"),)
    {"rows": connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 13")}
    {connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 14")}
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 15") or None
    [row for row in connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 16")]
    {row: connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 17") for row in ()}
    [connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 18") for connection in ()]
    (lambda connection: connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 19"))(fallback())
    (lambda rows=connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 20"): rows)()
    await fallback(connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 21"))
    f"{connection.execute('SELECT email FROM accounts LIMIT 10 OFFSET 22')}"
    [0][connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 23")]
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 24") if sql else None
    not connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 25")
    1 + connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 26")
    1 < connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 27")
    fallback(*connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 28"))


def after_transaction(dsn, other):
    from psycopg import connect

    connection = connect(dsn)
    with connection.cursor() as cursor, connection.transaction():
        pass
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 29")
    cursor.execute("SELECT email FROM accounts LIMIT 10 OFFSET 30")
    with connection.transaction():
        connection = other
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 31")


def generator_shapes(dsn, condition):
    from psycopg import connect

    connection = connect(dsn)
    {row for row in connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 32")}
    (row for row in connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 33"))
    (connection := condition) if condition else None
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 34")


def definition_expressions(dsn, decorate):
    from psycopg import connect

    connection = connect(dsn)

    @decorate(connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 37"))
    def nested(rows=connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 38")):
        return rows

    @decorate(connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 39"))
    class Nested:
        pass
