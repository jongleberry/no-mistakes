import boto3
from boto3.dynamodb.conditions import Attr


def max_items_clean(extra):
    client = boto3.client("dynamodb")
    qpager = client.get_paginator("query")

    for page in qpager.paginate(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        PaginationConfig={"MaxItems": 1},
    ):
        handle(page)

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": 10},
        )
    )

    pages = qpager.paginate(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        PaginationConfig={"MaxItems": 5},
    )
    list(pages)

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={**extra, "MaxItems": 3},
        )
    )

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            FilterExpression=None,
            PaginationConfig={"MaxItems": 2},
        )
    )

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            QueryFilter=None,
            Select="ALL_ATTRIBUTES",
            PaginationConfig={"MaxItems": 2},
        )
    )

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            ScanFilter=None,
            Select=None,
            PaginationConfig={"MaxItems": 2},
        )
    )


def max_items_reported(dyn_max, extra):
    client = boto3.client("dynamodb")
    qpager = client.get_paginator("query")
    spager = client.get_paginator("scan")

    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": 0},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": -1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": dyn_max},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": 5, **extra},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"MaxItems": 5, "MaxItems": 0},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            PaginationConfig={"PageSize": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            Limit=1,
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            FilterExpression="active = :yes",
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            FilterExpression=Attr("active").eq(True),
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            FilterExpression=dyn_max,
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(spager.paginate(TableName="orders", PaginationConfig={"MaxItems": 1}))
    list(
        spager.paginate(
            TableName="orders",
            FilterExpression="active = :yes",
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        spager.paginate(
            TableName="orders",
            ScanFilter={"active": {"ComparisonOperator": "EQ"}},
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            QueryFilter={"active": {"ComparisonOperator": "EQ"}},
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            Select="COUNT",
            PaginationConfig={"MaxItems": 1},
        )
    )
    list(
        qpager.paginate(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            Select=dyn_max,
            PaginationConfig={"MaxItems": 1},
        )
    )
