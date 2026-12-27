import psycopg.sql

def rows():
    import psycopg.rows
    with psycopg.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def outer():
    def inner():
        import psycopg.rows
        with psycopg.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

class Body:
    import psycopg.rows
    with psycopg.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

class Service:
    def method(self):
        import psycopg.rows
        with psycopg.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def before(items):
    import psycopg.rows
    for item in items:
        with psycopg.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def inside(items):
    for item in items:
        import psycopg.rows
        with psycopg.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def conditional(flag):
    if flag:
        import psycopg.rows
    with psycopg.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def attempt():
    try:
        import psycopg.rows
    except ImportError:
        pass
    with psycopg.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")
