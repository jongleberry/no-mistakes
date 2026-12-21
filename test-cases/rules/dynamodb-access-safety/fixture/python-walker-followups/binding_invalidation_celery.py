from celery import Celery, shared_task
from django.db.transaction import atomic

app = Celery("shop")


@shared_task
def task_a():
    return None


@shared_task
def task_b():
    return None


def clean_after_unconditional_invalidation(ctx, other):
    t_with = task_a
    with ctx() as t_with:
        pass
    with atomic():
        t_with.delay()

    t_for_nonempty = task_a
    for t_for_nonempty in [other()]:
        pass
    with atomic():
        t_for_nonempty.delay()

    t_for_else = task_a
    for _ in other():
        t_for_else = other()
    else:
        t_for_else = other()
    with atomic():
        t_for_else.delay()

    t_if_else = task_a
    if ctx():
        t_if_else = other()
    else:
        del t_if_else
    with atomic():
        t_if_else.delay()

    t_walrus = task_a
    if (t_walrus := other()):
        pass
    with atomic():
        t_walrus.delay()

    t_match_all = task_a
    match ctx():
        case 1:
            t_match_all = other()
        case _:
            t_match_all = other()
    with atomic():
        t_match_all.delay()

    t_match_cap_clean = task_a
    match ctx():
        case t_match_cap_clean:
            pass
    with atomic():
        t_match_cap_clean.delay()

    t_finally = task_a
    try:
        pass
    finally:
        t_finally = other()
    with atomic():
        t_finally.delay()

    t_type = task_a
    type t_type = int
    with atomic():
        t_type.delay()


def uncertain_after_partial_invalidation(cond, items, other):
    t_if = task_a
    if cond:
        t_if = other()
    with atomic():
        t_if.delay()

    t_for = task_a
    for t_for in items:
        pass
    with atomic():
        t_for.delay()

    t_while = task_a
    while cond:
        t_while = other()
    with atomic():
        t_while.delay()

    t_try = task_a
    try:
        t_try = other()
    except Exception:
        pass
    with atomic():
        t_try.delay()

    t_except_as = task_a
    try:
        pass
    except Exception as t_except_as:
        pass
    with atomic():
        t_except_as.delay()

    t_match = task_a
    match cond:
        case 1:
            t_match = other()
    with atomic():
        t_match.delay()

    t_match_cap = task_a
    match cond:
        case t_match_cap if cond:
            pass
    with atomic():
        t_match_cap.delay()

    t_cond_walrus = task_a
    _ = cond and (t_cond_walrus := other())
    with atomic():
        t_cond_walrus.delay()

    t_imp = task_a
    import json as t_imp
    with atomic():
        t_imp.delay()

    a_if = app
    if cond:
        a_if = other()
    with atomic():
        a_if.send_task("audit.log")


def definite_controls():
    with atomic():
        task_b.delay()
        app.send_task("billing.charge")
