from django.db import connection
import psycopg2

def global_driver():
    global psycopg2
    psycopg2.connect("").cursor().execute("SELECT 1")
    import sqlite3 as psycopg2

def outer():
    from django.db import connection as db
    def inner():
        nonlocal db
        db.cursor().execute("SELECT 2")
        db = None

def local_declaration():
    connection.cursor().execute("SELECT 3")
    connection: object

def nested_only():
    def child():
        connection = None
    class Holder:
        connection = None
    fn = lambda: (connection := None)
    [connection for connection in ()]
    connection.cursor().execute("SELECT 4")

def capture(subject):
    connection.cursor().execute("SELECT 5")
    match subject:
        case {"value": connection}:
            pass

def handler():
    connection.cursor().execute("SELECT 6")
    try:
        pass
    except Exception as connection:
        pass

def bound_by_walrus(items):
    connection.cursor().execute("SELECT 7")
    [item for item in items if (connection := item)]

def replaced_later():
    driver.connect("").cursor().execute("SELECT 8")

if enabled:
    import psycopg2 as driver
import sqlite3 as driver

if enabled:
    import psycopg2 as maybe
else:
    import sqlite3 as maybe

def ambiguous():
    maybe.connect("").cursor().execute("SELECT 9")

if enabled:
    from django.db import connection as guarded
    def lost():
        guarded.cursor().execute("SELECT 10")
guarded = other

def outer_shadow(psycopg2):
    def use_module():
        global psycopg2
        psycopg2.connect("").cursor().execute("SELECT 11")

def replace_global():
    global psycopg2
    import sqlite3 as psycopg2
    def inner():
        global psycopg2
        psycopg2.connect("").cursor().execute("SELECT id FROM a OFFSET 23")
    inner()
