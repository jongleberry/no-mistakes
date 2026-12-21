import boto3 as b3
import boto3.session
from boto3 import client as make_client, resource as make_resource, Session
from boto3.dynamodb.conditions import Key
import celery as cel
from django.db import transaction
import example.tasks as tasks_mod


def all_dynamo_branches(cond, items_list, extra, dyn_key, dyn_val, ctx_mgr, unknown):
    c = make_client("dynamodb")
    r = make_resource("dynamodb")
    s = Session()
    sc = s.client("dynamodb")
    sr = s.resource("dynamodb")
    t: object = r.Table("orders")

    c.batch_get_item(RequestItems={"orders": {"Keys": [{"pk": {"S": "1"}}, {"pk": {"S": "2"}}, {"pk": {"S": "3"}}]}})
    c.batch_get_item(RequestItems={"orders": {"Keys": [{"pk": {"S": "1"}}, *items_list]}})
    c.batch_get_item(RequestItems={"orders": {"Keys": unknown}})
    c.batch_get_item(RequestItems={"orders": unknown})
    c.batch_get_item(RequestItems=unknown)
    c.batch_get_item(RequestItems={**extra})
    r.batch_write_item(RequestItems={"orders": ({"PutRequest": {}}, {"PutRequest": {}}, {"PutRequest": {}})})
    r.batch_write_item(RequestItems={"orders": unknown})
    r.batch_write_item(RequestItems={**extra})
    r.batch_write_item(RequestItems=unknown)

    c.update_item(TableName="orders", Key={**extra})
    c.delete_item(TableName="orders", Key={dyn_key: {"S": "1"}})
    c.put_item(TableName="orders", Item=unknown)
    c.put_item(TableName="orders", Item={"pk": {"N": "1"}, "f": 1.5, "n": 42, "b": True, "c": 1j, "d": {"BOOL": False}})

    c.transact_get_items(
        TransactItems=[
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "k"}, "sk": {"N": "1"}}}},
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "k"}, "sk": {"N": "1"}}}},
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "k"}, "sk": {"S": dyn_val}}}},
        ]
    )
    c.transact_write_items(
        TransactItems=[
            {"Put": {"TableName": "orders", "Item": {"pk": "p", "sk": 1, "ok": True, "bad": dyn_val}}},
            {"Update": {"TableName": "orders", "Key": {**extra}}},
            {"Delete": {"TableName": "orders", "Key": {dyn_key: "v"}}},
            {"Other": {"TableName": "orders"}},
            unknown,
            *items_list,
        ]
    )
    c.transact_write_items(TransactItems=unknown)

    c.query(TableName="orders", KeyConditionExpression="pk = :pk", ExpressionAttributeNames=None)
    c.query(TableName="orders", KeyConditionExpression="#a = :pk", ExpressionAttributeNames={"#a": dyn_val})
    c.query(TableName="orders", KeyConditionExpression="#a = :pk", ExpressionAttributeNames={dyn_key: "pk"})
    c.query(TableName="orders", KeyConditionExpression="#a = :pk", ExpressionAttributeNames={**extra})
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").lt("z"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").lte("z"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").gt("a"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").gte("a"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").begins_with("p"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").between("a", "z"))
    t.query(KeyConditionExpression=Key("pk").eq("a") & Key("sk").unknown_op("x"))

    pager = sc.get_paginator("scan")
    for p in pager.paginate(TableName="orders"):
        if cond:
            return p
    for p in pager.paginate(TableName="orders"):
        for inner in items_list:
            break
        while cond:
            break
    for p in pager.paginate(TableName="orders"):
        with ctx_mgr():
            try:
                if cond:
                    pass
                elif unknown:
                    break
            except Exception:
                pass
            else:
                pass
            finally:
                pass
    for p in pager.paginate(TableName="orders"):
        match p:
            case _:
                break
    for p in pager.paginate(TableName="orders"):
        def inner_fn():
            return p
        class InnerCls:
            pass
    for p in pager.paginate(**extra):
        handle(p)
    for p in sr.Table("orders").paginate():
        pass

    if cond:
        import math
        from os import path as osp
        c = unknown
        x, y = unknown
        [a, *b] = unknown
    elif unknown:
        pass
    with ctx_mgr() as handle_var:
        handle_var = unknown
    try:
        sc = unknown
    except Exception as exc:
        pass
    else:
        pass
    finally:
        pass
    match cond:
        case 1:
            t = unknown
    while cond:
        c.get_item(TableName="orders", Key={"pk": {"S": "w"}})
    else:
        pass
    c += 1
    del c, x, y, a, b

    class Repo:
        pass

    def nested(p1, /, p2, *args, p3=None, **kwargs):
        return p1, p2, p3, args, kwargs

    from other import *
    return nested


def celery_branches(cond, ctx_mgr, items, x):
    app = cel.Celery("shop")

    @cel.shared_task(name="t.a")
    def ta():
        return None

    @app.task
    def tb():
        return None

    class Svc:
        def run(self):
            return None

    with transaction.atomic():
        tasks_mod.job_fn.delay()
        tasks_mod.job_fn.apply_async()
        app.send_task("manual")
        tmp: int = 1
        tmp += 2
        del tmp
        if cond:
            ta.delay()
        elif ctx_mgr:
            tb.delay()
        for item in items:
            ta.delay(item)
        else:
            pass
        while cond:
            ta.delay()
        else:
            pass
        try:
            ta.delay()
        except Exception as err:
            ta.delay(err)
        else:
            pass
        finally:
            pass
        match x:
            case 1:
                ta.delay()
        def inner_helper():
            ta.delay()
        class Inner:
            pass
        return x
    from other import *
