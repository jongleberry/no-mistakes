from celery import shared_task
from django.db.transaction import atomic


@shared_task
def dispatch_sample():
    return None


@atomic
def select(flag, local):
    target = dispatch_sample
    if flag:
        target = local
        return
    target.delay()


@atomic
def recover(local):
    try:
        target = dispatch_sample
    except ValueError:
        raise
    target.delay()


@atomic
def nested(flag, mode, local):
    target = dispatch_sample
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
    target.delay()


@atomic
def partial(flag, mode, local):
    target = local
    if flag:
        target = dispatch_sample
        if mode:
            return
    target.delay()


@atomic
def cleanup(flag, local):
    target = local
    try:
        if flag:
            target = dispatch_sample
            return
    finally:
        target.delay()
        target = dispatch_sample
    target.delay()


@atomic
def handler(flag, local):
    target = local
    try:
        if flag:
            target = dispatch_sample
            raise ValueError
    except ValueError:
        target.delay()


@atomic
def choose(items, local):
    for item in items:
        if item:
            target = dispatch_sample
            break
        else:
            continue
    else:
        target = dispatch_sample
    target.delay()


@atomic
def repeat(flag, local):
    while True:
        target = dispatch_sample
        if flag:
            break
        return
    target.delay()


@atomic
def expressions(flag, local):
    assert (selected := dispatch_sample) and selected.delay()
    (direct := dispatch_sample).delay()
    flag or (fallback := dispatch_sample) and fallback.delay()
    maybe = local
    flag and (maybe := dispatch_sample)
    maybe.delay()
    optional = local
    (optional := dispatch_sample) if flag else optional.delay()
    optional.delay()
    (same := dispatch_sample) if flag else (same := dispatch_sample)
    same.delay()


@atomic
def pages(local, pager):
    for page in pager.paginate(TableName="samples", KeyConditionExpression="pk = :pk",
                               ExpressionAttributeValues={":pk": dispatch_sample.delay()},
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
            target = dispatch_sample
    else:
        target = dispatch_sample
    target.delay()


@atomic
def override(local):
    target = dispatch_sample
    try:
        return
    finally:
        target.delay()
        return
    target.delay()


@atomic
def unknown(flag, registry, local):
    target = dispatch_sample
    if flag:
        target = registry[flag]
    target.delay()


@atomic
def incomplete(mode, local):
    target = dispatch_sample
    match mode:
        case 1:
            return
        case _ if mode:
            target = local
    target.delay()


@atomic
def loop_else(flag, local):
    while flag:
        target = dispatch_sample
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
        target = dispatch_sample
    target.delay()
