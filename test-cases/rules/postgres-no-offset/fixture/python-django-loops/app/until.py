import django.db

def before():
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 1")

while ready():
    import django
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 2")

def after():
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 3")

def local():
    import django.db
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 4")
    while ready():
        import django
        with django.db.connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a OFFSET 5")
    with django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 6")
