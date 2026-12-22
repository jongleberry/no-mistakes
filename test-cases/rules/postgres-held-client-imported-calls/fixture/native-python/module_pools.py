from psycopg_pool import ConnectionPool
import courier
import db
from db import imported_pool, imported_other
from helpers import non_pool_helper
import ledger

mod_primary = ConnectionPool("postgres://example.invalid/primary")
mod_secondary = ConnectionPool("postgres://example.invalid/secondary")
mod_alias = mod_primary
mod_typed_ctor: ConnectionPool = ConnectionPool("postgres://example.invalid/typed")
mod_typed_alias: ConnectionPool = mod_primary
mod_annotated: ConnectionPool | None = None
mod_factory = db.build_pool()
mod_factory_alias = mod_factory
imported_reexport = imported_pool


def helper_using_module_pool():
    with mod_primary.connection() as c:
        c.execute("select 1")


def module_concrete_same_and_distinct():
    with mod_primary.connection() as conn:
        with mod_secondary.connection() as other:
            other.execute("select 1")
        with mod_alias.connection() as dup:
            dup.execute("select 1")
        helper_using_module_pool()
        courier.send()
    with mod_secondary.connection() as other:
        helper_using_module_pool()
    courier.send()


def module_typed_and_annotated():
    with mod_typed_ctor.connection() as conn:
        with mod_typed_alias.connection() as other:
            other.execute("select 1")
        mod_annotated.getconn()


def module_factory_and_alias():
    conn = mod_factory.getconn()
    courier.send()
    mod_factory.putconn(conn)
    courier.send()

    with mod_factory.connection() as conn:
        mod_factory_alias.getconn()


def imported_pool_external_reacquire_and_clean():
    conn = imported_pool.getconn()
    courier.send()
    imported_pool.putconn(conn)
    courier.send()

    with imported_pool.connection() as conn:
        with imported_reexport.connection() as dup:
            dup.execute("select 1")
        with imported_other.connection() as other:
            other.execute("select 1")
        ledger.audit(non_pool_helper)


def imported_wrong_pool_release():
    conn = imported_pool.getconn()
    imported_other.putconn(conn)
    courier.send()
    imported_pool.putconn(conn)


def module_attr_pool():
    conn = db.pool.getconn()
    courier.send()
    db.pool.putconn(conn)
    courier.send()


def shadowed_param_does_not_alias_module_pool(mod_primary: str):
    mod_primary.strip()
