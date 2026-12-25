def each_rule(dsn, order_id, name, after, ids, rows):
    from psycopg2 import connect

    cur = connect(dsn).cursor()
    cur.execute("SELECT email FROM accounts ORDER BY id LIMIT 5 OFFSET 5", (after,))
    cur.execute("SELECT email FROM accounts ORDER BY id LIMIT 5 OFFSET %(skip)s", {"skip": after})
    cur.execute("SELECT * FROM accounts WHERE id = %s", (order_id,))
    cur.execute("UPDATE accounts SET name = %s", (name,))
    cur.execute("SELECT email FROM accounts WHERE id::text = %s LIMIT 1", (order_id,))
    cur.execute("SELECT email FROM accounts WHERE id IN %s ORDER BY id LIMIT 5 OFFSET 5", (ids,))
    cur.executemany("UPDATE accounts SET name = %s", rows)
    cur.executemany("SELECT email FROM accounts ORDER BY id LIMIT 5 OFFSET %s", vars_list=rows)


def later_lines(dsn, email, skip, emails):
    from psycopg2 import connect

    cur = connect(dsn).cursor()
    cur.execute(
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
    # `($1)` is longer than `%s`, so the first literal grows.
    cur.execute(
        "SELECT email FROM accounts WHERE email IN %s AND name IN %s AND id IN %s AND email IN %s "
        "ORDER BY email LIMIT 5 OFFSET"
        " 5",
        (emails, emails, emails, emails),
    )
    cur.execute(
        "SELECT email FROM accounts WHERE email IN %s AND name IN %s AND id IN %s AND email IN %s ORDER BY email LIMIT 5 OFFSET"
        " 5",
        (emails, emails, emails, emails),
    )
    # `$1` is shorter than its marker, so the first literal shrinks.
    cur.execute(
        "SELECT email FROM accounts WHERE email IN (%(first_email)s, %(other_email)s, %(third)s, "
        "%(fourth)s, %(fifth)s, %(sixth)s, %(seventh)s, %(eighth)s, %(ninth)s, %(tenth)s) "
        "ORDER BY email LIMIT 5 OFFSET 5",
        {},
    )


def unreadable(dsn, order_id, table, args, options, statement):
    from psycopg2 import connect, sql

    cur = connect(dsn).cursor()
    cur.execute(f"SELECT email FROM {table} WHERE id = %s", (order_id,))
    cur.execute("SELECT email FROM {} WHERE id = %s".format(table), (order_id,))
    cur.execute(sql.SQL("SELECT email FROM accounts WHERE id = %s"), (order_id,))
    cur.execute("SELECT email FROM accounts WHERE id = %s", *args)
    cur.execute("SELECT email FROM accounts WHERE id = %s", **options)
    cur.execute("SELECT email FROM accounts WHERE id = %s", params=(order_id,))
    cur.execute("SELECT email FROM accounts WHERE id = %s", (order_id,), prepare=True)
    cur.execute("SELECT email FROM accounts WHERE id = %b", (order_id,))
    cur.execute("SELECT email FROM accounts WHERE name LIKE 'a%' AND id = %s", (order_id,))
    cur.execute("SELECT email FROM accounts WHERE id = %s OR name = %(name)s", args)
    cur.executemany(statement, args)
    cur.executemany("SELECT email FROM accounts")
    # Psycopg 2 runs these, but they do not parse with a parameter.
    cur.execute("SELECT email FROM accounts WHERE name IS %s LIMIT 5 OFFSET 5", (None,))
    cur.execute("SELECT email FROM accounts WHERE id IN%s LIMIT 5 OFFSET 5", (args,))
    cur.executemany("SELECT email FROM accounts WHERE name IS %s LIMIT 5 OFFSET 5", args)
    cur.executemany("SELECT email FROM accounts WHERE id IN%s LIMIT 5 OFFSET 5", args)
