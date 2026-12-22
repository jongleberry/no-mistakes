import boto3
import boto3.dynamodb.conditions
import boto3.session
from boto3 import Session, client as b3_client, resource as b3_resource
from boto3.dynamodb.conditions import Attr, Key


def clean_twins(local, items, other):
    # All-branch rebind to unrelated values (no DynamoDB kwargs)
    b_mod = boto3
    b_mod = other()
    b_mod.Session().resource("dynamodb").Table("orders").scan()

    b_sess_mod = boto3.session
    b_sess_mod = other()
    b_sess_mod.Session().client("dynamodb").scan()

    b_ddb_mod = boto3.dynamodb
    b_ddb_mod = other()
    tbl = boto3.resource("dynamodb").Table("orders")
    tbl.query(KeyConditionExpression=Key("pk").eq("1"))

    c_mod = boto3.dynamodb.conditions
    c_mod = other()
    _ = c_mod

    c_fn = b3_client
    c_fn = other
    c_fn("dynamodb").scan()

    r_fn = b3_resource
    r_fn = other
    r_fn("dynamodb").Table("orders").scan()

    s_cls = Session
    s_cls = other
    s_cls().resource("dynamodb").Table("orders").scan()

    sess = boto3.Session()
    sess = other()
    sess.client("dynamodb").scan()

    # Non-dynamodb service stays clean even on uncertain boto3
    b_u = boto3
    if local:
        b_u = other()
    b_u.client("s3").list_buckets()
    b_u.Session().resource("s3")

    # Definite valid query with Key + Attr + Condition + IntVar
    k_cls = Key
    a_cls = Attr
    if local:
        k_cls = Key
        a_cls = Attr
    tbl.query(
        KeyConditionExpression=k_cls("pk").eq("1") & k_cls("sk").eq("2"),
        FilterExpression=a_cls("active").eq(True),
    )

    # Capped paginator using definite IntVar counter
    count = 0
    if local:
        count = 1
    for page in boto3.client("dynamodb").get_paginator("query").paginate(
        TableName="orders", KeyConditionExpression="pk = :pk"
    ):
        count += 1
        if count >= 2:
            break
