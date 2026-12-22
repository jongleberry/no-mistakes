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
        target.s()


@atomic
def rebind(local):
    target = local
    try:
        target = local
    finally:
        target.delay()


@atomic
def early(flag, local):
    try:
        if flag:
            target = local
            return
        target = local
        raise ValueError
    finally:
        target.delay()


@atomic
def parameter(target, local):
    try:
        target = local
    finally:
        target.delay()


@atomic
def pages(local, pager):
    try:
        prepare()
    finally:
        pages = pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk")
        target = local
    for page in pages:
        break
    target.delay()


@atomic
def managed(flag, manager, local):
    target = local
    if flag:
        target = publish_sample
        with manager:
            return
    target.delay()


@atomic
def suppress(manager, local):
    with manager:
        target = local
        raise ValueError
    target.delay()


@atomic
def iterate(items, manager, local):
    target = local
    for item in items:
        if item:
            target = publish_sample
            with manager:
                continue
            publish_sample.delay()
        target = local
        with manager:
            break
        publish_sample.delay()
    else:
        target = local
    target.delay()


@atomic
async def async_managed(flag, manager, local):
    target = local
    if flag:
        target = publish_sample
        async with manager:
            return
    target.delay()


@atomic
async def async_suppress(manager, local):
    async with manager:
        target = local
        raise ValueError
    target.delay()


@atomic
async def async_iterate(items, manager, local):
    target = local
    for item in items:
        if item:
            target = publish_sample
            async with manager:
                continue
            publish_sample.delay()
        target = local
        async with manager:
            break
        publish_sample.delay()
    else:
        target = local
    target.delay()


@atomic
def mixed(flag, manager, local):
    target = local
    with manager:
        if flag:
            target = local
            raise ValueError
    target.delay()


@atomic
def suppress_cleanup(manager, local):
    with manager:
        try:
            raise ValueError
        finally:
            target = local
    target.delay()


@atomic
def handled(manager, local):
    target = local
    with manager:
        try:
            raise ValueError
        except:
            return
    target.delay()
