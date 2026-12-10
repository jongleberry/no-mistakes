# no-mistakes-disable-file postgres-no-offset: legacy cursor use
def run(cur, sql):
    cur.execute(sql)
