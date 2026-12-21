import boto3


def paginator_unbounded(cond, mode):
    pager = boto3.client("dynamodb").get_paginator("query")

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if page["Items"]:
            break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if found(page):
            return page

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if not page["Items"]:
            continue
        break

    pages = 0
    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if page["Items"]:
            pages += 1
        if pages >= 3:
            break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        try:
            handle(page)
            break
        except ValueError:
            pass

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if cond:
            break

    for idx, page in enumerate(pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")):
        handle(page)

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        match mode:
            case 1:
                break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if cond:
            continue
        pages += 1
        if pages >= 3:
            break


def paginator_bounded(cond, mode):
    pager = boto3.client("dynamodb").get_paginator("query")

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        handle(page)
        break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        if cond:
            return page
        else:
            break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        try:
            handle(page)
        finally:
            break

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        try:
            handle(page)
            break
        except ValueError:
            return None

    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        match mode:
            case 1:
                break
            case _:
                return None

    pages = 0
    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        pages += 1
        if pages >= 3:
            break

    rev_pages = 0
    for page in pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk"):
        rev_pages += 1
        if 3 <= rev_pages:
            break

    for idx, page in enumerate(pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")):
        if idx >= 3:
            break

    for [lidx, page] in enumerate(pager.paginate(TableName="orders", KeyConditionExpression="pk = :pk")):
        if lidx > 2:
            break
