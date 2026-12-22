import boto3

client = boto3.client("dynamodb")


def select(flag, local):
    target = client
    if flag:
        target = local
        return
    target.scan()


def recover(local):
    try:
        target = client
    except ValueError:
        raise
    target.scan()


def nested(flag, mode, local):
    target = client
    if flag:
        target = local
        if mode:
            return
        else:
            raise ValueError
    elif mode:
        target = local
        match mode:
            case 1:
                return
            case _:
                raise ValueError
    elif mode is None:
        target = local
        try:
            return
        except ValueError:
            raise
    target.scan()


def partial(flag, mode, local):
    target = local
    if flag:
        target = client
        if mode:
            return
    target.scan()


def cleanup(flag, local):
    target = local
    try:
        if flag:
            target = client
            return
    finally:
        target.scan()
        target = client
    target.scan()


def handler(flag, local):
    target = local
    try:
        if flag:
            target = client
            raise ValueError
    except ValueError:
        target.scan()


def choose(items, local):
    for item in items:
        if item:
            target = client
            break
        else:
            continue
    else:
        target = client
    target.scan()


def repeat(flag, local):
    while True:
        target = client
        if flag:
            break
        return
    target.scan()


def expressions(flag, local):
    assert (selected := client) and selected.scan()
    (direct := client).scan()
    flag or (fallback := client) and fallback.scan()
    maybe = local
    flag and (maybe := client)
    maybe.scan()
    optional = local
    (optional := client) if flag else optional.scan()
    optional.scan()
    (same := client) if flag else (same := client)
    same.scan()


def pages(local, pager):
    pager = client.get_paginator("query")
    for page in pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk",
                               ExpressionAttributeValues={":pk": client.scan()},
                               PaginationConfig={"MaxItems": 2}):
        break


def finish(items, local):
    for item in items:
        try:
            if item:
                break
            continue
        finally:
            target = client
    else:
        target = client
    target.scan()


def override(local):
    target = client
    try:
        return
    finally:
        target.scan()
        return
    target.scan()


def unknown(flag, registry, local):
    target = client
    if flag:
        target = registry[flag]
    target.scan()


def incomplete(mode, local):
    target = client
    match mode:
        case 1:
            return
        case _ if mode:
            target = local
    target.scan()


def loop_else(flag, local):
    while flag:
        target = client
        break
    else:
        return
    target.scan()


def carried(events, local):
    target = local
    while True:
        if next(events):
            break
        target = client
    target.scan()
