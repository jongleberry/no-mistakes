import boto3
import boto3.dynamodb
import boto3.dynamodb.conditions
import boto3.dynamodb.conditions as conds
from boto3.dynamodb import conditions as ddb_conditions
from boto3.dynamodb.conditions import Attr, Key


def filter_cases(status):
    table = boto3.resource("dynamodb").Table("orders")
    client = boto3.client("dynamodb")
    pager = client.get_paginator("query")

    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=Attr("status").eq("open"),
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=~Attr("deleted").exists() & Attr("active").eq(True),
    )
    cond = Attr("status").eq("open")
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=cond,
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=Attr("tags").size().gt(0),
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=boto3.dynamodb.conditions.Attr("status").eq("open"),
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=conds.Attr("status").eq("open"),
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=ddb_conditions.Attr("status").eq("open"),
    )
    client.query(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        FilterExpression=f"status = {status}",
    )
    for page in pager.paginate(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        FilterExpression=Attr("active").eq(True),
    ):
        handle(page)


def filter_with_parameter_attr(Attr):
    table = boto3.resource("dynamodb").Table("orders")
    table.query(
        KeyConditionExpression=Key("pk").eq("o1") & Key("sk").gt("a"),
        FilterExpression=Attr("status").eq("open"),
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=None,
    )
    table.query(
        KeyConditionExpression=Key("pk").eq("o1"),
        FilterExpression=Attr("status").eq("open"),  # a parameter named Attr is still a filter
    )
