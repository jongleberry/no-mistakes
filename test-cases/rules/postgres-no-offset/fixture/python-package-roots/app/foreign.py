import django.db

def rows():
    from x import django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def outer():
    def inner():
        from x import django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

class Body:
    from x import django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

class Service:
    def method(self):
        from x import django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def before(items):
    from x import django
    for item in items:
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def inside(items):
    for item in items:
        from x import django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def conditional(flag):
    if flag:
        from x import django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def attempt():
    try:
        from x import django
    except ImportError:
        pass
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")
