import os
import boto3
from boto3.dynamodb.conditions import Key


def make_ctx():
    return object()


def make_fake():
    return object()


def should_retry():
    return False


def run_checks():
    mode = os.environ.get("MODE", "")
    endpoints = os.environ.get("ENDPOINTS", "").split(",")

    dynamodb = boto3.resource("dynamodb")
    if os.environ.get("IS_OFFLINE"):
        dynamodb = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
    orders = dynamodb.Table("orders")

    if mode == "local":
        ddb_branch = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
    elif mode == "stage":
        ddb_branch = boto3.resource("dynamodb", region_name="us-west-2")
    else:
        ddb_branch = boto3.resource("dynamodb")

    ddb_for = boto3.resource("dynamodb")
    for url in endpoints:
        ddb_for = boto3.resource("dynamodb", endpoint_url=url)

    for url in ["http://localhost:8000"]:
        ddb_for_ne = boto3.resource("dynamodb", endpoint_url=url)

    ddb_while = boto3.resource("dynamodb")
    while should_retry():
        ddb_while = boto3.resource("dynamodb", region_name="us-east-1")

    try:
        ddb_try = boto3.resource("dynamodb", region_name="us-east-1")
    except RuntimeError:
        ddb_try = boto3.resource("dynamodb", region_name="us-west-2")
    finally:
        ddb_fin = boto3.resource("dynamodb")

    with make_ctx():
        ddb_with = boto3.resource("dynamodb")

    match mode:
        case "local":
            ddb_match = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
        case _:
            ddb_match = boto3.resource("dynamodb")

    if mode == "a":
        fake = make_fake()
    else:
        fake = make_fake()

    orders.query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_branch.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_for.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_for_ne.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_while.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_try.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_fin.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_with.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    ddb_match.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
    fake.scan()
