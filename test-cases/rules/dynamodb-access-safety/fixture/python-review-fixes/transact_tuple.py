import boto3


def tuple_transactions(extra):
    client = boto3.client("dynamodb")
    client.transact_write_items(
        TransactItems=(
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "same"}, "sk": {"S": "1"}}}},
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "same"}, "sk": {"S": "1"}}}},
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "other"}, "sk": {"S": "2"}}}},
        )
    )
    client.transact_get_items(
        TransactItems=(
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "a"}, "sk": {"S": "1"}}}},
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "b"}, "sk": {"S": "2"}}}},
            {"Get": {"TableName": "orders", "Key": {"pk": {"S": "c"}, "sk": {"S": "3"}}}},
        )
    )
    client.transact_write_items(
        TransactItems=(
            *extra,
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "dup"}, "sk": {"S": "9"}}}},
            {"Delete": {"TableName": "orders", "Key": {"pk": {"S": "dup"}, "sk": {"S": "9"}}}},
        )
    )
