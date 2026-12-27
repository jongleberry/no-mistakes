def rows():
    import django.db
    import django.conf
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def outer():
    def inner():
        import django.db
        import django.conf
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

class Body:
    import django.db
    import django.conf
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

class Service:
    def method(self):
        import django.db
        import django.conf
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def before(items):
    import django.db
    import django.conf
    for item in items:
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def inside(items):
    for item in items:
        import django.db
        import django.conf
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 1")

def conditional(flag):
    if flag:
        import django.db
        import django.conf
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

def attempt():
    try:
        import django.db
        import django.conf
    except ImportError:
        pass
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")
