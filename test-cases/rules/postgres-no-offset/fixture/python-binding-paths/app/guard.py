try:
    import psycopg2
except ImportError:
    raise

def load():
    psycopg2.connect("").cursor().execute("SELECT id FROM a OFFSET 20")

if enabled:
    from psycopg2 import connect

def rows():
    connect("").cursor().execute("SELECT id FROM a OFFSET 20")
