from celery import shared_task
from django.db.transaction import atomic


@shared_task
def publish_sample():
    return None


@atomic
def first_binding(local, key):
    try:
        target = publish_sample
    finally:
        target.delay()


@atomic
def rebind(local):
    target = local
    try:
        target = publish_sample
    finally:
        target.delay()


@atomic
def early(flag, local):
    try:
        if flag:
            target = publish_sample
            return
        target = publish_sample
        raise ValueError
    finally:
        target.delay()


@atomic
def parameter(target, local):
    try:
        target = publish_sample
    finally:
        target.delay()


@atomic
def pages(local, pager):
    try:
        prepare()
    finally:
        pages = pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk")
        target = publish_sample
    for page in pages:
        consume(page)
    target.delay()


@atomic
def managed(flag, manager, local):
    target = publish_sample
    if flag:
        target = local
        with manager:
            return
    target.delay()


@atomic
def suppress(manager, local):
    with manager:
        target = publish_sample
        raise ValueError
    target.delay()


@atomic
def iterate(items, manager, local):
    target = publish_sample
    for item in items:
        if item:
            target = local
            with manager:
                continue
            publish_sample.delay()
        target = publish_sample
        with manager:
            break
        target = local
    else:
        target = publish_sample
    target.delay()


@atomic
async def async_managed(flag, manager, local):
    target = publish_sample
    if flag:
        target = local
        async with manager:
            return
    target.delay()


@atomic
async def async_suppress(manager, local):
    async with manager:
        target = publish_sample
        raise ValueError
    target.delay()


@atomic
async def async_iterate(items, manager, local):
    target = publish_sample
    for item in items:
        if item:
            target = local
            async with manager:
                continue
            publish_sample.delay()
        target = publish_sample
        async with manager:
            break
        target = local
    else:
        target = publish_sample
    target.delay()


@atomic
def mixed(flag, manager, local):
    target = local
    with manager:
        if flag:
            target = publish_sample
            raise ValueError
    target.delay()


@atomic
def suppress_cleanup(manager, local):
    with manager:
        try:
            raise ValueError
        finally:
            target = publish_sample
    target.delay()


@atomic
def handled(manager, local):
    target = publish_sample
    with manager:
        try:
            raise ValueError
        except:
            return
    target.delay()
