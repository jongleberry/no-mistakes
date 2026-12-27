import django.db

def rows():
    import other as django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def outer():
    def inner():
        import other as django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

class Body:
    import other as django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

class Service:
    def method(self):
        import other as django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def before(items):
    import other as django
    for item in items:
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def inside(items):
    for item in items:
        import other as django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def conditional(flag):
    if flag:
        import other as django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def attempt():
    try:
        import other as django
    except ImportError:
        pass
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")
