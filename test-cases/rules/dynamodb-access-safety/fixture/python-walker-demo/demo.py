import boto3
from boto3.dynamodb.conditions import Attr, Key
from celery import shared_task
from django.db.transaction import atomic


@shared_task
def send_receipt():
    return None


def demo(ctx, cond, other):
    client = boto3.client("dynamodb")
    ddb = boto3.resource("dynamodb")
    qpager = client.get_paginator("query")
    tenant_orders = ddb.Table("tenant-orders")

    assert client.scan(TableName="orders")
    with atomic():
        assert send_receipt.delay()

    c_rebound = boto3.client("dynamodb")
    with ctx() as c_rebound:
        pass
    c_rebound.scan()

    task_branch = send_receipt
    if cond:
        task_branch = other()
    with atomic():
        task_branch.delay()

    task_both = send_receipt
    if cond:
        task_both = other()
    else:
        task_both = other()
    with atomic():
        task_both.delay()

    list(qpager.paginate(TableName="orders", KeyConditionExpression="pk = :pk", PaginationConfig={"MaxItems": 1}))
    list(qpager.paginate(TableName="orders", KeyConditionExpression="pk = :pk", FilterExpression=Attr("active").eq(True), PaginationConfig={"MaxItems": 1}))
    tenant_orders.query(KeyConditionExpression=Key("tenant-id").eq("t1"), ExpressionAttributeNames={"#__nm_k0": "other"})
