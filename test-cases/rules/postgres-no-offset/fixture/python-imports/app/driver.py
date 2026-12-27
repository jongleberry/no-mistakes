import psycopg2

def rows():
    conn = psycopg2.connect("")
    with conn.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")
        return cursor.fetchall()

if __name__ == "__main__":
    rows()
