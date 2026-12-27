from .queries import PAGE

try:
    import django.db
except ImportError:
    raise

def rows():
    with django.db.connection.cursor() as cursor:
        cursor.execute(PAGE)
        cursor.execute("SELECT id FROM a OFFSET 10")
