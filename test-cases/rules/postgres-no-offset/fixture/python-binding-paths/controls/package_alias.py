if enabled:
    import django.db as django
import django.conf

def rows():
    django.connection.cursor().execute("SELECT 1")
