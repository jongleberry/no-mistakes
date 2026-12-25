async def export(make_pool, sink):
    import asyncpg

    pool = make_pool(asyncpg)
    conn = await pool.acquire()
    await sink.write(conn)
    await pool.release(conn)
