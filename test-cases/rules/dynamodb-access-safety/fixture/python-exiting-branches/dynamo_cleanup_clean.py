import boto3

ddb = boto3.resource("dynamodb")
client = boto3.client("dynamodb")


def first_binding(local, key):
    try:
        target = ddb.Table("samples")
    finally:
        target.get_item(Key=key)


def rebind(local):
    target = local
    try:
        target = local
    finally:
        target.scan()


def early(flag, local):
    try:
        if flag:
            target = local
            return
        target = local
        raise ValueError
    finally:
        target.scan()


def parameter(target, local):
    try:
        target = local
    finally:
        target.scan()


def pages(local, pager):
    pager = client.get_paginator("query")
    try:
        prepare()
    finally:
        pages = pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk")
        target = local
    for page in pages:
        break
    target.scan()


def managed(flag, manager, local):
    target = local
    if flag:
        target = ddb.Table("samples")
        with manager:
            return
    target.scan()


def suppress(manager, local):
    with manager:
        target = local
        raise ValueError
    target.scan()


def iterate(items, manager, local):
    target = local
    for item in items:
        if item:
            target = ddb.Table("samples")
            with manager:
                continue
            client.scan()
        target = local
        with manager:
            break
        client.scan()
    else:
        target = local
    target.scan()


async def async_managed(flag, manager, local):
    target = local
    if flag:
        target = ddb.Table("samples")
        async with manager:
            return
    target.scan()


async def async_suppress(manager, local):
    async with manager:
        target = local
        raise ValueError
    target.scan()


async def async_iterate(items, manager, local):
    target = local
    for item in items:
        if item:
            target = ddb.Table("samples")
            async with manager:
                continue
            client.scan()
        target = local
        async with manager:
            break
        client.scan()
    else:
        target = local
    target.scan()


def mixed(flag, manager, local):
    target = local
    with manager:
        if flag:
            target = local
            raise ValueError
    target.scan()


def suppress_cleanup(manager, local):
    with manager:
        try:
            raise ValueError
        finally:
            target = local
    target.scan()


def handled(manager, local):
    target = local
    with manager:
        try:
            raise ValueError
        except:
            return
    target.scan()
