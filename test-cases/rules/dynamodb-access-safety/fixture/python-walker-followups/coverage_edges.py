import boto3
from celery import Celery, shared_task
from django.db.transaction import atomic, atomic as mod_tx

mod_client = boto3.client("dynamodb")
mod_client += 1
mod_del = boto3.client("dynamodb")
del mod_del
mod_ann: object = boto3.client("dynamodb")
type mod_type = int
with (mod_ctx := object()) as mod_with:
    mod_with_body = boto3.client("dynamodb")
if mod_client:
    mod_branch = 1
assert mod_ann, (mod_msg := "ok")
try:
    pass
except Exception:
    pass

mod_app = Celery("shop")
with object() as mod_celery_with:
    mod_celery_inner = 1
mod_c2 = boto3.client("dynamodb")
if mod_c2:
    mod_c2 = object()
if mod_app:
    mod_app = object()
    mod_none = object()
    mod_tx = object()
type mod_celery_type = int
(mod_expr := 1)
assert mod_app, (mod_celery_msg := "ok")
if __name__ == "__main__":
    raise (mod_raise := RuntimeError("stop"))

class ModCls(object, kw=1):
    pass


def fn_edges(cond, items, dyn_key, other):
    c = boto3.client("dynamodb")
    if cond:
        c = other()
    c.get_paginator(dyn_key)
    c_fn = boto3.client
    if cond:
        c_fn = other
    c_fn("dynamodb").scan()
    r = boto3.resource("dynamodb")
    if cond:
        r = other()
    r.Table("orders").scan()
    c.get_paginator("query")
    if cond:
        c = other()
    c.get_paginator("query")

    qpager = boto3.client("dynamodb").get_paginator("query")
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": 1, dyn_key: 2},
        )
    )
    for _ in [1, 2]:
        if cond:
            break
    else:
        pass
    while cond:
        if cond:
            break
    else:
        pass
    _ = {x for x in items}
    _ = {x: x for x in items}
    _ = (x for x in items)

    @shared_task
    def local_t():
        return None

    with atomic():
        _ = {local_t.delay() for _ in items}
        _ = {k: local_t.delay() for k in items}
        _ = (local_t.delay() for _ in items)
        for _ in [1, 2]:
            if cond:
                break
        else:
            pass
        while cond:
            if cond:
                break
        else:
            pass
        a_u = mod_app
        if cond:
            a_u = other()
        a_u.sub.send_task("x")
        a_u().send_task("y")

    dec_u = shared_task
    if cond:
        dec_u = other

    @dec_u
    def maybe_task():
        return None

    @a_u.task
    def maybe_app_task():
        return None

    with atomic():
        maybe_task.delay()
        maybe_app_task.delay()
