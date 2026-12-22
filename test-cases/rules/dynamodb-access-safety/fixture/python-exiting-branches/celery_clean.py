from celery import shared_task
from django.db.transaction import atomic


@shared_task
def dispatch_sample():
    return None


@atomic
def select(flag, local):
    target = local
    if flag:
        target = dispatch_sample
        return
    target.delay()


@atomic
def recover(local):
    try:
        target = local
    except ValueError:
        raise
    target.delay()


@atomic
def nested(flag, mode, local):
    target = local
    if flag:
        target = dispatch_sample
        if mode:
            return
        else:
            raise ValueError
    elif mode:
        target = dispatch_sample
        match mode:
            case 1:
                return
            case _:
                raise ValueError
    elif mode is None:
        target = dispatch_sample
        try:
            return
        except ValueError:
            raise
    target.delay()


@atomic
def partial(flag, mode, local):
    target = local
    if flag:
        target = local
        if mode:
            return
    target.delay()


@atomic
def cleanup(flag, local):
    target = local
    try:
        if flag:
            target = local
            return
    finally:
        target.delay()
        target = local
    target.delay()


@atomic
def handler(flag, local):
    target = local
    try:
        if flag:
            target = local
            raise ValueError
    except ValueError:
        target.delay()


@atomic
def choose(items, local):
    for item in items:
        if item:
            target = local
            break
        else:
            continue
    else:
        target = local
    target.delay()


@atomic
def repeat(flag, local):
    while True:
        target = local
        if flag:
            break
        return
    target.delay()


@atomic
def expressions(flag, local):
    assert (selected := local) and selected.delay()
    (direct := local).delay()
    flag or (fallback := local) and fallback.delay()
    maybe = local
    flag and (maybe := local)
    maybe.delay()
    optional = local
    (optional := local) if flag else optional.delay()
    optional.delay()
    (same := local) if flag else (same := local)
    same.delay()


@atomic
def pages(local, pager):
    for page in pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk",
                               ExpressionAttributeValues={":pk": local.delay()},
                               PaginationConfig={"MaxItems": 2}):
        break


@atomic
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
    target.delay()


@atomic
def override(local):
    target = local
    try:
        return
    finally:
        target.delay()
        return
    target.delay()


@atomic
def unknown(flag, registry, local):
    target = local
    if flag:
        target = registry[flag]
    target.delay()


@atomic
def incomplete(mode, local):
    target = local
    match mode:
        case 1:
            return
        case _ if mode:
            target = local
    target.delay()


@atomic
def loop_else(flag, local):
    while flag:
        target = local
        break
    else:
        return
    target.delay()


@atomic
def carried(events, local):
    target = local
    while True:
        if next(events):
            break
        target = local
    target.delay()
