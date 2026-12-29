import psycopg2
import sqlite3

psycopg2.connect = sqlite3.connect
try:
    import psycopg2.sql
except ImportError:
    pass


def rows():
    cursor = psycopg2.connect(":memory:").cursor()
    cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")
