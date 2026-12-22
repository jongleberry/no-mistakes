import boto3

ddb = boto3.resource("dynamodb")
client = boto3.client("dynamodb")


def first_binding(local, key):
    try:
        target = ddb.Table("samples")
    finally:
        target.scan()


def rebind(local):
    target = local
    try:
        target = ddb.Table("samples")
    finally:
        target.scan()


def early(flag, local):
    try:
        if flag:
            target = ddb.Table("samples")
            return
        target = ddb.Table("samples")
        raise ValueError
    finally:
        target.scan()


def parameter(target, local):
    try:
        target = ddb.Table("samples")
    finally:
        target.scan()


def pages(local, pager):
    pager = client.get_paginator("query")
    try:
        prepare()
    finally:
        pages = pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk")
        target = ddb.Table("samples")
    for page in pages:
        consume(page)
    target.scan()


def managed(flag, manager, local):
    target = ddb.Table("samples")
    if flag:
        target = local
        with manager:
            return
    target.scan()


def suppress(manager, local):
    with manager:
        target = ddb.Table("samples")
        raise ValueError
    target.scan()


def iterate(items, manager, local):
    target = ddb.Table("samples")
    for item in items:
        if item:
            target = local
            with manager:
                continue
            client.scan()
        target = ddb.Table("samples")
        with manager:
            break
        target = local
    else:
        target = ddb.Table("samples")
    target.scan()


async def async_managed(flag, manager, local):
    target = ddb.Table("samples")
    if flag:
        target = local
        async with manager:
            return
    target.scan()


async def async_suppress(manager, local):
    async with manager:
        target = ddb.Table("samples")
        raise ValueError
    target.scan()


async def async_iterate(items, manager, local):
    target = ddb.Table("samples")
    for item in items:
        if item:
            target = local
            async with manager:
                continue
            client.scan()
        target = ddb.Table("samples")
        async with manager:
            break
        target = local
    else:
        target = ddb.Table("samples")
    target.scan()


def mixed(flag, manager, local):
    target = local
    with manager:
        if flag:
            target = client
            raise ValueError
    target.scan()


def suppress_cleanup(manager, local):
    with manager:
        try:
            raise ValueError
        finally:
            target = client
    target.scan()


def handled(manager, local):
    target = client
    with manager:
        try:
            raise ValueError
        except:
            return
    target.scan()
