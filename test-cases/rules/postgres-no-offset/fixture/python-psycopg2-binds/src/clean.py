def lookups(dsn, order_id, ids):
    from psycopg2 import connect

    cur = connect(dsn).cursor()
    cur.execute("SELECT email FROM accounts WHERE id = %s", (order_id,))
    cur.execute("SELECT email FROM accounts WHERE id = %(id)s", {"id": order_id})
    cur.execute(query="SELECT email FROM accounts WHERE id = %s", vars=(order_id,))
    cur.execute(vars=(order_id,), query="SELECT email FROM accounts WHERE id = %s")
    cur.execute("SELECT email FROM accounts WHERE id = ANY(%s)", (ids,))
    # Psycopg 2 writes a tuple with its parentheses.
    cur.execute("SELECT email FROM accounts WHERE id IN %s", (ids,))
    cur.execute("SELECT email FROM accounts WHERE id in %(ids)s", {"ids": ids})
    cur.execute("SELECT email FROM accounts WHERE name IS NOT DISTINCT FROM %s LIMIT 5", (None,))
    cur.execute(
        "SELECT email FROM accounts WHERE id = %(id)s OR id = %(id)s LIMIT 2",
        {"id": order_id},
    )


def percent_signs(dsn):
    from psycopg2 import connect

    cur = connect(dsn).cursor()
    # Without bind arguments the text is sent as it is written.
    cur.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10")
    cur.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10", None)
    cur.execute("SELECT email FROM accounts WHERE name LIKE '%x' LIMIT 10", vars=None)
    cur.execute("SELECT email FROM accounts WHERE name LIKE '%%x' LIMIT 10", ())


def writes(dsn, order_id, email, name, rows):
    from psycopg2 import connect

    cur = connect(dsn).cursor()
    cur.execute("UPDATE accounts SET name = %s WHERE id = %s", (name, order_id))
    cur.execute("DELETE FROM accounts WHERE id IN %(ids)s", {"ids": (order_id,)})
    cur.execute(
        "INSERT INTO accounts (id, email, name) VALUES (%s, %s, %s)",
        (order_id, email, name),
    )
    cur.executemany("INSERT INTO accounts (id, email) VALUES (%s, %s)", rows)
    cur.executemany("UPDATE accounts SET name = %(name)s WHERE id = %(id)s", vars_list=rows)
    cur.executemany(vars_list=rows, query="DELETE FROM accounts WHERE id = %s")
