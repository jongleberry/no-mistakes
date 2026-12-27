import psycopg2
def broken():
    psycopg2.connect("").cursor().execute("SELECT id FROM a OFFSET 20")
    import sqlite3 as psycopg2

def switch(fallback):
    cursor = psycopg2.connect("").cursor()
    for i in range(2):
        if i:
            cursor.execute("SELECT id FROM a OFFSET 20")
        cursor = fallback

if __name__ == "__main__":
    import psycopg2 as driver
    def main():
        driver.connect("").cursor().execute("SELECT id FROM a OFFSET 20")
    main()
