import boto3
from boto3.dynamodb.conditions import Key


def key_alias_clean(extra):
    ddb = boto3.resource("dynamodb")
    tenant_orders = ddb.Table("tenant-orders")
    reserved = ddb.Table("reserved-items")

    tenant_orders.query(
        KeyConditionExpression=Key("tenant-id").eq("t1") & Key("order-ts").gt("2026-01")
    )
    tenant_orders.query(KeyConditionExpression=Key(name="tenant-id").eq("t1"))
    reserved.query(KeyConditionExpression=Key("status").eq("open") & Key("and").eq("x"))
    tenant_orders.query(
        KeyConditionExpression=Key("tenant-id").eq("t1"),
        ExpressionAttributeNames={"#__nm_k0": "other"},
    )
    tenant_orders.query(
        KeyConditionExpression=Key("tenant-id").eq("t1"),
        ExpressionAttributeNames={**extra},
    )
    tenant_orders.query(
        KeyConditionExpression="#t = :t",
        ExpressionAttributeNames={"#t": "tenant-id"},
    )


def key_alias_reported():
    ddb = boto3.resource("dynamodb")
    tenant_orders = ddb.Table("tenant-orders")
    reserved = ddb.Table("reserved-items")

    tenant_orders.query(KeyConditionExpression=Key("missing-key").eq("t1"))
    reserved.query(KeyConditionExpression=Key("status").gt("open"))
    tenant_orders.query(KeyConditionExpression="tenant-id = :t")
