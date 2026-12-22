from fake_pg import ConnectionPool
import courier


def fake_driver_pool_uncertain(pool: ConnectionPool):
    conn = pool.getconn()
    courier.send()
    pool.putconn(conn)

    local = ConnectionPool("postgres://example.invalid/fake")
    c2 = local.getconn()
    courier.send()
    local.putconn(c2)
