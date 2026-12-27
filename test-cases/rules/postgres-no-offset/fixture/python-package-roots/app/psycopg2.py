import psycopg2

def rows():
    import psycopg2.sql
    with psycopg2.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def outer():
    def inner():
        import psycopg2.sql
        with psycopg2.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

class Body:
    import psycopg2.sql
    with psycopg2.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

class Service:
    def method(self):
        import psycopg2.sql
        with psycopg2.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def before(items):
    import psycopg2.sql
    for item in items:
        with psycopg2.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def inside(items):
    for item in items:
        import psycopg2.sql
        with psycopg2.connect("").cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def conditional(flag):
    if flag:
        import psycopg2.sql
    with psycopg2.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def attempt():
    try:
        import psycopg2.sql
    except ImportError:
        pass
    with psycopg2.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")
