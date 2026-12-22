from celery import shared_task
from django.db.transaction import atomic


@shared_task
def send_receipt():
    return None


def loop_and_try_reported(cond, items, other):
    # Literal loop: continue before rebind
    t_lit_pre = send_receipt
    for _ in [1, 2]:
        if cond:
            continue
        t_lit_pre = other()
    with atomic():
        t_lit_pre.delay()

    # Literal loop: continue after bind & before rebind
    for _ in [1, 2]:
        t_lit_mid = send_receipt
        if cond:
            continue
        t_lit_mid = other()
    with atomic():
        t_lit_mid.delay()

    # Literal loop: break after bind & before rebind (skips else)
    for _ in [1, 2]:
        t_lit_brk = send_receipt
        if cond:
            break
        t_lit_brk = other()
    else:
        t_lit_brk = other()
    with atomic():
        t_lit_brk.delay()

    # Dynamic loop: continue before rebind
    t_dyn_pre = send_receipt
    for _ in items:
        if cond:
            continue
        t_dyn_pre = other()
    with atomic():
        t_dyn_pre.delay()

    # Dynamic loop: continue after bind & before rebind
    for _ in items:
        t_dyn_mid = send_receipt
        if cond:
            continue
        t_dyn_mid = other()
    with atomic():
        t_dyn_mid.delay()

    # Dynamic loop: break after bind & before rebind
    for _ in items:
        t_dyn_brk = send_receipt
        if cond:
            break
        t_dyn_brk = other()
    with atomic():
        t_dyn_brk.delay()

    # While loop: continue before rebind
    t_w_pre = send_receipt
    while cond():
        if items:
            continue
        t_w_pre = other()
    with atomic():
        t_w_pre.delay()

    # While loop: continue after bind & before rebind
    while cond():
        t_w_mid = send_receipt
        if items:
            continue
        t_w_mid = other()
    with atomic():
        t_w_mid.delay()

    # While loop: break after bind & before rebind
    while cond():
        t_w_brk = send_receipt
        if items:
            break
        t_w_brk = other()
    with atomic():
        t_w_brk.delay()

    # try: binds task, raises, then rebinds -> visible in except and after
    try:
        t_try = send_receipt
        raise RuntimeError("boom")
        t_try = other()
    except RuntimeError:
        with atomic():
            t_try.delay()

    try:
        t_try_after = send_receipt
        if cond:
            raise RuntimeError("boom")
        t_try_after = other()
    except RuntimeError:
        pass
    with atomic():
        t_try_after.delay()

    # Nested if inside try binds task, raises, then rebinds
    try:
        if cond:
            t_try_if = send_receipt
            raise RuntimeError("boom")
            t_try_if = other()
    except RuntimeError:
        with atomic():
            t_try_if.delay()
