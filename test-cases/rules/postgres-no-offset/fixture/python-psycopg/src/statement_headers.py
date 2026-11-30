def branches(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()
    if cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 81"):
        pass
    elif cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 82"):
        pass


def loops(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()
    for row in cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 83"):
        pass
    from psycopg import connect
    cur = connect(dsn).cursor()
    while cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 84"):
        break


async def async_loops(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()
    async for row in cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 85"):
        pass


def contexts(dsn):
    from psycopg import connect

    conn = connect(dsn)
    with conn.execute("SELECT email FROM accounts LIMIT 10 OFFSET 86") as result:
        pass


async def async_contexts(dsn):
    from psycopg import connect

    conn = connect(dsn)
    async with conn.execute("SELECT email FROM accounts LIMIT 10 OFFSET 87") as result:
        pass


def errors(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()
    try:
        pass
    except pick_error(cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 88")):
        pass


def matches(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()
    match cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 89"):
        case None if cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 90"):
            pass
        case cur if cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 91"):
            pass


def definitions(dsn):
    from psycopg import connect

    cur = connect(dsn).cursor()

    @decorate(cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 92"))
    def load(
        value: annotate(cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 93"))
        = cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 94"),
    ) -> annotate(cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 95")):
        pass

    class Loader(base(cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 96"))):
        pass

    assert cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 97")


def captured_guards(dsn, value):
    from psycopg import connect

    cur = connect(dsn).cursor()
    match value:
        case [*cur] if cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 98"):
            pass
        case {**cur} if cur.execute("SELECT email FROM accounts LIMIT 10 OFFSET 99"):
            pass
