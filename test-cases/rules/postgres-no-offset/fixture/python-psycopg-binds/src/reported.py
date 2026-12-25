def each_rule(dsn, order_id, name, after):
    from psycopg import connect

    conn = connect(dsn)
    conn.execute("SELECT email FROM accounts ORDER BY id LIMIT 5 OFFSET 5", (after,))
    conn.execute("SELECT email FROM accounts ORDER BY id LIMIT 5 OFFSET %s", (after,))
    conn.execute("SELECT * FROM accounts WHERE id = %s", (order_id,))
    conn.execute("UPDATE accounts SET name = %(name)s", {"name": name})
    conn.execute("SELECT email FROM accounts WHERE id::text = %s LIMIT 1", (order_id,))


def later_lines(dsn, email, skip, emails):
    from psycopg import connect

    conn = connect(dsn)
    conn.execute(
        """
        SELECT email
        FROM accounts
        WHERE email = %(email)s
        ORDER BY email
        LIMIT 10
        OFFSET %(skip)s
        """,
        {"email": email, "skip": skip},
    )
    # The parameters are longer than their markers, from `$10` on.
    conn.execute(
        "SELECT email FROM accounts WHERE email IN (%s, %s, %s, %s, %s, %s, %s, %s, "
        "%s, %s, %s, %s, %s, %s, %s, %s) ORDER BY email LIMIT 5 OFFSET"
        " 5",
        emails,
    )
    conn.execute(
        "SELECT email FROM accounts WHERE email IN (%s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s) ORDER BY email LIMIT 5 OFFSET"
        " 5",
        emails,
    )
    # The parameters are shorter than their markers.
    conn.execute(
        "SELECT email FROM accounts WHERE email IN (%(first_email)s, %(other_email)s) "
        "ORDER BY email LIMIT 5 "
        "OFFSET 5",
        {"first_email": email, "other_email": email},
    )


def unreadable(dsn, order_id, table, args, options, statement):
    from psycopg import connect, sql

    conn = connect(dsn)
    conn.execute(f"SELECT email FROM {table} WHERE id = %s", (order_id,))
    conn.execute("SELECT email FROM {} WHERE id = %s".format(table), (order_id,))
    conn.execute(sql.SQL("SELECT email FROM accounts WHERE id = %s"), (order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = %s", *args)
    conn.execute("SELECT email FROM accounts WHERE id = %s", **options)
    conn.execute("SELECT email FROM accounts WHERE id = %s", (order_id,), cache=True)
    conn.execute("SELECT email FROM accounts WHERE name LIKE 'a%' AND id = %s", (order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = %s OR name = %(name)s", args)
    conn.execute("SELECT email FROM accounts WHERE id = %d", (order_id,))
    conn.execute(statement, (order_id,))
    conn.execute("SELECT email FROM accounts WHERE id = %(id)s OR id = %(id)t", args)


def not_postgresql(dsn, ids):
    from psycopg import connect

    conn = connect(dsn)
    # Psycopg 3 sends `IN $1`, which the server rejects.
    conn.execute("SELECT email FROM accounts WHERE id IN %s LIMIT 5 OFFSET 5", (ids,))
