import boto3


def paginator_consumption_shapes(dynamic_op, extra):
    client = boto3.client("dynamodb")
    pager = client.get_paginator("scan")
    qpager = client.get_paginator("query")

    pages = client.get_paginator("scan").paginate(TableName="orders")
    for page in pages:
        handle(page)

    spages = client.get_paginator("scan").paginate(TableName="orders")
    for page in spages:
        handle(page)
        break

    qpages = qpager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")
    for page in qpages:
        handle(page)
        break

    epages = qpager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")
    for idx, page in enumerate(epages):
        if idx >= 3:
            break

    mpages = qpager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")
    if dynamic_op:
        for page in mpages:
            handle(page)
            break
    else:
        list(mpages)

    _ = [p for p in client.get_paginator("scan").paginate(TableName="orders")]
    _ = (p for p in pager.paginate(TableName="orders"))
    tuple(client.get_paginator("scan").paginate(TableName="orders"))
    consume(client.get_paginator("scan").paginate(TableName="orders"))
    client.get_paginator("scan").paginate(TableName="orders").build_full_result()

    full_pages = client.get_paginator("scan").paginate(TableName="orders")
    full_pages.build_full_result()

    _bad_pages = pager.paginate(**extra)

    client.get_paginator("list_tables")
    client.get_paginator(operation_name="list_backups")
    list(client.get_paginator("list_tables").paginate())
    client.get_paginator(dynamic_op)


def paginator_yield_from():
    client = boto3.client("dynamodb")
    yield from client.get_paginator("scan").paginate(TableName="orders")


def paginator_return():
    client = boto3.client("dynamodb")
    return client.get_paginator("scan").paginate(TableName="orders")
