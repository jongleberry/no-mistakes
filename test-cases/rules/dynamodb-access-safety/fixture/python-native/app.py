import boto3
from boto3.dynamodb.conditions import Key
from celery import Celery, shared_task
from example.db import atomic
from example.tasks import notify_order

celery_app = Celery("shop")


@shared_task
def send_receipt(order_id):
    return order_id


@shared_task(name="billing.charge")
def charge_order(order_id):
    return order_id


@celery_app.task
def sync_ledger(order_id):
    return order_id


def dynamo_low_level(session_opts, dynamic_names, dynamic_op, extra_kwargs):
    client = boto3.client("dynamodb")
    client.scan(TableName="orders")
    client.query(
        TableName="orders",
        KeyConditionExpression="pk = :pk AND sk > :sk",
        Limit=10,
    )
    client.query(
        TableName="orders",
        IndexName="missing",
        KeyConditionExpression="status = :s",
    )
    client.query(
        TableName="orders",
        IndexName="byStatus",
        ConsistentRead=True,
        KeyConditionExpression="status = :s",
    )
    client.query(
        TableName="orders",
        KeyConditionExpression="#p = :pk",
        ExpressionAttributeNames={"#p": "pk"},
    )
    client.query(
        TableName="orders",
        KeyConditionExpression="#p = :pk",
        ExpressionAttributeNames={"#p": "bad"},
    )
    client.query(
        TableName="orders",
        KeyConditionExpression="#p = :pk",
        ExpressionAttributeNames=dynamic_names,
    )
    client.query(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        FilterExpression="active = :yes",
    )
    client.put_item(
        TableName="orders",
        Item={"pk": {"S": "o1"}, "tenantId": {"S": "TENANT#abc"}},
    )
    client.put_item(
        TableName="orders",
        Item={"pk": {"S": "o2"}},
    )
    client.put_item(
        TableName="sessions",
        Item={"pk": {"S": "s1"}},
    )
    client.batch_write_item(
        RequestItems={
            "orders": [
                {"PutRequest": {"Item": {"pk": {"S": "1"}}}},
                {"PutRequest": {"Item": {"pk": {"S": "2"}}}},
                {"PutRequest": {"Item": {"pk": {"S": "3"}}}},
            ]
        }
    )
    client.transact_write_items(
        TransactItems=[
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "same"}, "sk": {"S": "1"}}}},
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "same"}, "sk": {"S": "1"}}}},
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "other"}, "sk": {"S": "2"}}}},
        ]
    )
    session = boto3.Session(**session_opts)
    sclient = session.client("dynamodb")
    scan_pager = sclient.get_paginator("scan")
    for page in scan_pager.paginate(TableName="orders"):
        handle(page)
    bounded_pager = sclient.get_paginator("query")
    for page in bounded_pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        handle(page)
        break
    unused_pager = sclient.get_paginator("scan")
    discard(unused_pager)
    list(scan_pager.paginate(TableName="orders"))
    sclient.get_paginator(dynamic_op)
    for row_id in ["a", "b"]:
        client.get_item(TableName="orders", Key={"pk": {"S": row_id}, "tenantId": {"S": "TENANT#x"}})
    client.scan(**extra_kwargs)


def dynamo_resource(name):
    ddb = boto3.resource("dynamodb")
    table = ddb.Table("orders")
    table.scan()
    table.query(KeyConditionExpression=Key("pk").eq("o1"))
    table.query(KeyConditionExpression=Key("bad").eq("x"))
    table.put_item(Item={"pk": "o3", "tenantId": "TENANT#ok"})
    table.put_item(Item={"pk": "o4", "tenantId": "BAD#nope"})
    dyn = ddb.Table(name)
    dyn.query(KeyConditionExpression=Key("pk").eq("x"))


def counterexamples(other, cursor, param_client):
    other.scan("SELECT 1")
    cursor.query("SELECT * FROM orders")
    param_client.scan(TableName="orders")


def shadowed(boto3, param):
    client = boto3.client("dynamodb")
    client.scan(TableName=param)
    local = boto3.client("dynamodb")
    local = other_store
    local.scan(TableName="orders")


def queue_cases(name, fake, on_commit):
    with atomic():
        send_receipt.delay(name)
        charge_order.apply_async(args=[name])
        sync_ledger.delay(name)
        notify_order.delay(name)
        celery_app.send_task("audit.log", args=[name])
        celery_app.send_task(name)
        send_receipt.s(name)
        on_commit(lambda: send_receipt.delay("deferred"))
        fake.delay(name)
    send_receipt.delay("outside")


@atomic
def decorated_tx(order_id):
    send_receipt.delay(order_id)


def queue_shadowed(atomic, send_receipt):
    with atomic():
        send_receipt.delay("safe")
