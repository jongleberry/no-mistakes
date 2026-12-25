def lookups(dsn, order_id, ids):
    from psycopg import connect

    conn = connect(dsn)
    conn.execute("SELECT email FROM accounts WHERE id = %s", (order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = %(id)s", {"id": order_id})
    conn.execute("SELECT email FROM accounts WHERE id = %b", (order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = %(id)t", {"id": order_id})
    conn.execute(query="SELECT email FROM accounts WHERE id = %s", params=(order_id,))
    conn.execute(params=(order_id,), query="SELECT email FROM accounts WHERE id = %s")
    conn.execute("SELECT email FROM accounts WHERE id = %s", (order_id,), prepare=True)
    conn.execute("SELECT email FROM accounts WHERE id = %s", binary=True, params=(order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = ANY(%s)", (ids,))
    conn.execute(
        "SELECT email FROM accounts WHERE id = %(id)s OR id = %(id)s LIMIT 2",
        {"id": order_id},
    )


def percent_signs(dsn):
    from psycopg import connect

    conn = connect(dsn)
    # Without bind arguments the text is sent as it is written.
    conn.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10")
    conn.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10", None)
    conn.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10", params=None)
    conn.execute("SELECT email FROM accounts WHERE name LIKE '%%x' LIMIT 10", ())
    # Psycopg 3 reads no marker in a `%` before a line break: this is a modulo.
    conn.execute(
        """
        SELECT email FROM accounts WHERE length(name) %
        2 = %s LIMIT 10
        """,
        (0,),
    )


def writes(dsn, order_id, email, name):
    from psycopg import connect

    conn = connect(dsn)
    conn.execute("UPDATE accounts SET name = %s WHERE id = %s", (name, order_id))
    conn.execute("DELETE FROM accounts WHERE id = %(id)s", {"id": order_id})
    conn.execute(
        "INSERT INTO accounts (id, email, name) VALUES (%s, %s, %s)",
        (order_id, email, name),
    )
