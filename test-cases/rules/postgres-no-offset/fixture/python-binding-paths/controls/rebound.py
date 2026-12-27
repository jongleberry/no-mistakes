if enabled:
    import django.db
import django.conf
django = other

def rows():
    django.db.connection.cursor().execute("SELECT 1")
