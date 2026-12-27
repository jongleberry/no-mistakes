try:
    import django.db
    import django.conf
    import django.db as database
    import django.conf as settings
    import django.db as replaced
except ImportError:
    raise

def rows():
    django.db.connection.cursor().execute("SELECT 1")
    database.connection.cursor().execute("SELECT 2")
    replaced.connection.cursor().execute("SELECT 3")

replaced = other

def shadow():
    django.db.connection.cursor().execute("SELECT 4")
    import django.conf

import django.utils
