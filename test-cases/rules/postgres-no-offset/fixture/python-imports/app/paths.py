from django.db import connection
import psycopg2

def choose(preview, fallback):
    cursor = psycopg2.connect("").cursor()
    if preview:
        cursor = fallback
    elif cursor.execute("SELECT id FROM a OFFSET 20"):
        return True

def report(mode, fallback):
    cursor = connection.cursor()
    match mode:
        case "preview":
            cursor = fallback
        case "live" if cursor.execute("SELECT id FROM a OFFSET 20"):
            return True

def load():
    try:
        cursor = connection.cursor()
    except RuntimeError:
        return []
    else:
        cursor.execute("SELECT id FROM a OFFSET 20")
