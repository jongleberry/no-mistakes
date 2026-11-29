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
