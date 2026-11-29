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
