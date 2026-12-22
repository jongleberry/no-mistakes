import boto3

client = boto3.client("dynamodb")


def select(flag, local):
    target = local
    if flag:
        target = client
        return
    target.scan()


def recover(local):
    try:
        target = local
    except ValueError:
        raise
    target.scan()


def nested(flag, mode, local):
    target = local
    if flag:
        target = client
        if mode:
            return
        else:
            raise ValueError
    elif mode:
        target = client
        match mode:
            case 1:
                return
            case _:
                raise ValueError
    elif mode is None:
        target = client
        try:
            return
        except ValueError:
            raise
    target.scan()


def partial(flag, mode, local):
    target = local
    if flag:
        target = local
        if mode:
            return
    target.scan()


def cleanup(flag, local):
    target = local
    try:
        if flag:
            target = local
            return
    finally:
        target.scan()
        target = local
    target.scan()


def handler(flag, local):
    target = local
    try:
        if flag:
            target = local
            raise ValueError
    except ValueError:
        target.scan()


def choose(items, local):
    for item in items:
        if item:
            target = local
            break
        else:
            continue
    else:
        target = local
    target.scan()


def repeat(flag, local):
    while True:
        target = local
        if flag:
            break
        return
    target.scan()


def expressions(flag, local):
    assert (selected := local) and selected.scan()
    (direct := local).scan()
    flag or (fallback := local) and fallback.scan()
    maybe = local
    flag and (maybe := local)
    maybe.scan()
    optional = local
    (optional := local) if flag else optional.scan()
    optional.scan()
    (same := local) if flag else (same := local)
    same.scan()


def pages(local, pager):
    pager = client.get_paginator("query")
    for page in pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk",
                               ExpressionAttributeValues={":pk": local.scan()},
                               PaginationConfig={"MaxItems": 2}):
        break


def finish(items, local):
    for item in items:
        try:
            if item:
                break
            continue
        finally:
            target = local
    else:
        target = local
    target.scan()


def override(local):
    target = local
    try:
        return
    finally:
        target.scan()
        return
    target.scan()


def unknown(flag, registry, local):
    target = local
    if flag:
        target = registry[flag]
    target.scan()


def incomplete(mode, local):
    target = local
    match mode:
        case 1:
            return
        case _ if mode:
            target = local
    target.scan()


def loop_else(flag, local):
    while flag:
        target = local
        break
    else:
        return
    target.scan()


def carried(events, local):
    target = local
    while True:
        if next(events):
            break
        target = local
    target.scan()
