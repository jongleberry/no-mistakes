import boto3


def comprehension_shadowing_cases(unrelated_clients, pairs, keys):
    client = boto3.client("dynamodb")
    table = boto3.resource("dynamodb").Table("orders")

    _ = [client.scan() for client in unrelated_clients]
    _ = {client.scan() for client in unrelated_clients}
    _ = {client.scan(): table.scan() for client, table in pairs}
    _ = (client.scan() for client in unrelated_clients)
    _ = [x for client in unrelated_clients if client.scan()]
    _ = [x for client in unrelated_clients for x in client.scan()]

    _ = [
        client.scan()
        for client in client.query(
            TableName="orders",
            KeyConditionExpression="pk = :pk",
            FilterExpression="active = :y",
        )["Items"]
    ]
    _ = [table.get_item(Key={"pk": k}) for k in keys]
    client.scan(TableName="orders")
