import boto3
from boto3.dynamodb.conditions import Key


def comprehension_loop_cases(keys, groups):
    table = boto3.resource("dynamodb").Table("orders")

    _ = [table.get_item(Key={"pk": k}) for k in keys]
    _ = {table.get_item(Key={"pk": k})["Item"]["id"] for k in keys}
    _ = {k: table.get_item(Key={"pk": k}) for k in keys}
    _ = {table.get_item(Key={"pk": k})["Item"]["id"]: k for k in keys}
    _ = (table.get_item(Key={"pk": k}) for k in keys)
    _ = [k for k in keys if table.get_item(Key={"pk": k}).get("Item")]
    _ = [r for g in groups for r in table.query(KeyConditionExpression=Key("pk").eq(g))["Items"]]

    for g in groups:
        _ = [r for r in table.query(KeyConditionExpression=Key("pk").eq(g))["Items"]]

    _ = [item for item in table.query(KeyConditionExpression=Key("pk").eq("o1"))["Items"]]
    _ = (item for item in table.query(KeyConditionExpression=Key("pk").eq("o1"))["Items"])
    table.get_item(Key={"pk": "o1"})
