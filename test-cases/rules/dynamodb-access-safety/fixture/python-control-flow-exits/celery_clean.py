from celery import shared_task
from django.db.transaction import atomic


@shared_task
def send_receipt():
    return None


def loop_and_try_clean(cond, items, other):
    # Literal loop: continue after rebind to unrelated
    t_lit_post = send_receipt
    for _ in [1, 2]:
        t_lit_post = other()
        if cond:
            continue
    with atomic():
        t_lit_post.delay()

    # Literal loop: continue in nested loop belongs to inner loop only
    t_lit_nested = send_receipt
    for _ in [1, 2]:
        for _ in items:
            if cond:
                continue
        t_lit_nested = other()
    with atomic():
        t_lit_nested.delay()

    # Literal loop: continue before rebind with else rebind (no break)
    t_lit_else = send_receipt
    for _ in [1, 2]:
        if cond:
            continue
        t_lit_else = other()
    else:
        t_lit_else = other()
    with atomic():
        t_lit_else.delay()

    # Dynamic loop: continue after rebind with else rebind (no break)
    t_dyn_else = send_receipt
    for _ in items:
        t_dyn_else = other()
        if cond:
            continue
    else:
        t_dyn_else = other()
    with atomic():
        t_dyn_else.delay()

    # Dynamic loop: nested continue before outer rebind with else rebind
    t_dyn_nested = send_receipt
    for _ in items:
        for _ in [1, 2]:
            if cond:
                continue
        t_dyn_nested = other()
    else:
        t_dyn_nested = other()
    with atomic():
        t_dyn_nested.delay()

    # While loop: continue after rebind with else rebind (no break)
    t_w_else = send_receipt
    while cond():
        t_w_else = other()
        if items:
            continue
    else:
        t_w_else = other()
    with atomic():
        t_w_else.delay()

    # While loop: nested continue before outer rebind with else rebind
    t_w_nested = send_receipt
    while cond():
        for _ in [1, 2]:
            if items:
                continue
        t_w_nested = other()
    else:
        t_w_nested = other()
    with atomic():
        t_w_nested.delay()

    # Nested function inside loop/try does not leak break/continue/try state
    t_fn_iso = send_receipt
    for _ in [1, 2]:
        def inner():
            for _ in items:
                continue
            return other()
        t_fn_iso = inner()
    with atomic():
        t_fn_iso.delay()

    # try clean twin: except rebinds before delay
    try:
        t_try_clean = send_receipt
        raise RuntimeError("boom")
    except RuntimeError:
        t_try_clean = other()
        with atomic():
            t_try_clean.delay()

    # try clean twin: only binds unrelated
    try:
        t_try_unrel = other()
        raise RuntimeError("boom")
    except RuntimeError:
        with atomic():
            t_try_unrel.delay()
