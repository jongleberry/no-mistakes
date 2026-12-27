from celery import shared_task
from django.db import transaction
from .tasks import send_receipt


class DryRunTask:
    def delay(self, order):
        pass


def closure(order):
    task = send_receipt

    def dispatch():
        task.delay(order)

    task = DryRunTask()
    with transaction.atomic():
        dispatch()  # dry run
        task = send_receipt
        dispatch()  # publishes
        send_receipt.delay(order)


def late_binding(order):
    task = DryRunTask()

    def dispatch():
        task.delay(order)

    task = send_receipt
    with transaction.atomic():
        dispatch()


def jobs(ids):
    return (send_receipt.delay(i) for i in ids if send_receipt.delay(i))


def eager(ids):
    return [send_receipt.delay(i) for i in ids]


def immediate(order):
    return (i for i in send_receipt.delay(order))


def submit(ids):
    with transaction.atomic():
        pending = jobs(ids)
        eager(ids)
        immediate(ids[0])
    list(pending)


@shared_task(bind=True)
def conditional(self, dry_run):
    target = self
    if dry_run:
        target = DryRunTask()
    with transaction.atomic():
        target.retry()
        unrelated = DryRunTask()
        unrelated.retry()


def sibling_helpers(order):
    task = send_receipt

    def dispatch():
        task.delay(order)

    def relay(task):
        dispatch()

    with transaction.atomic():
        relay(DryRunTask())


def expression_order(order):
    task = DryRunTask()

    def dispatch(*args):
        task.delay(order)

    with transaction.atomic():
        (dispatch(), (task := send_receipt))
        (dispatch(), (task := DryRunTask()))
        dispatch((task := send_receipt))
        dispatch((task := DryRunTask()))


def change_task(order):
    task = send_receipt

    def dispatch(*args):
        task.delay(order)

    def disable():
        nonlocal task
        task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt

    disable()
    with transaction.atomic():
        dispatch()  # disabled before the transaction
        enable()
        dispatch()  # enabled in the transaction
        disable()
        dispatch()  # disabled again

    def enable_and_dispatch():
        nonlocal task
        task = send_receipt
        dispatch()

    with transaction.atomic():
        enable_and_dispatch()
        dispatch(disable())
        dispatch(enable())
        dispatch(disable(), enable())
        dispatch(enable(), disable())
        (enable(), task.delay(order))
        (disable(), task.delay(order))


def parameter_dispatch(order):
    def dispatch(task=send_receipt):
        task.delay(order)

    with transaction.atomic():
        dispatch(send_receipt)
        dispatch()


def intervening_assignment(order):
    task = send_receipt

    def disable():
        nonlocal task
        task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt

    def dispatch():
        task.delay(order)

    with transaction.atomic():
        (disable(), (task := send_receipt), dispatch())
        (enable(), (task := DryRunTask()), dispatch())
        dispatch()  # dry-run assignment persists


def enclosing_frame(order):
    task = send_receipt

    def middle():
        def disable():
            nonlocal task
            task = DryRunTask()

        disable()

    def shadowing():
        task = DryRunTask()

        def enable():
            nonlocal task
            task = send_receipt

        enable()
        task.delay(order)

    middle()
    with transaction.atomic():
        task.delay(order)  # disabled in middle
        shadowing()
        task.delay(order)  # shadowing had its own local


def clause_order(order, condition):
    task = send_receipt

    def dispatch():
        task.delay(order)

    def disable():
        nonlocal task
        task = DryRunTask()

    def enable():
        nonlocal task
        if condition:
            task = send_receipt
            return
        else:
            task = send_receipt
            return

    with transaction.atomic():
        [dispatch() for _ in (disable(),)]
        [dispatch() for _ in (enable(),)]
        disable()
        enable()
        dispatch()  # enabled on either return path


def uncertain_writes(order, flag):
    task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt

    def cleanup():
        nonlocal task
        try:
            return
        finally:
            task = DryRunTask()

    with transaction.atomic():
        enable() if flag else (task := DryRunTask())
        task.delay(order)  # one branch publishes
        task = send_receipt
        cleanup()
        task.delay(order)  # the finalizer may replace the receiver


def replace_callable(order):
    def dispatch():
        send_receipt.delay(order)

    def noop():
        pass

    def disable():
        nonlocal dispatch
        dispatch = noop

    with transaction.atomic():
        (disable(), dispatch())


def module_dispatch(task=send_receipt):
    task.delay()


def forward_task():
    with transaction.atomic():
        module_dispatch()
        module_dispatch(send_receipt)


def alternative_paths(order, flag):
    task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt

    def dispatch():
        task.delay(order)

    def wrapper():
        if flag:
            enable()
        else:
            dispatch()

    with transaction.atomic():
        wrapper()


def assignment_result(order):
    task = DryRunTask()

    def reset():
        nonlocal task
        task = send_receipt
        return DryRunTask()

    with transaction.atomic():
        (task := reset())
        task.delay(order)  # the return value overwrites reset's nonlocal write


def maybe_dispatch(task, dry_run):
    if dry_run:
        task = DryRunTask()
    task.delay(42)


current_task = send_receipt


def disable_receipts():
    global current_task
    current_task = DryRunTask()


def dispatch_current(order):
    current_task.delay(order)


def changing_bindings(order, flag):
    task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt
        return DryRunTask()

    disable_receipts()
    with transaction.atomic():
        maybe_dispatch(send_receipt, flag)
        dispatch_current(order)
        [task.delay(order) for task in (enable(),)]  # comprehension-local task
        task.delay(order)  # outer task was enabled


def alias_after_write(order):
    task = send_receipt

    def disable():
        nonlocal task
        task = DryRunTask()

    def enable():
        nonlocal task
        task = send_receipt

    with transaction.atomic():
        (disable(), (alias := task), alias.delay(order))
        (enable(), (alias := task), alias.delay(order))
        alias.delay(order)


BOUND = True


@shared_task(bind=BOUND)
def configured(self, page):
    with transaction.atomic():
        self.delay(page)
        self.retry()


def recursive_helper(order):
    task = DryRunTask()

    def dispatch(n):
        nonlocal task
        if n:
            task = send_receipt
            dispatch(n - 1)
        else:
            task.delay(order)

    with transaction.atomic():
        dispatch(1)
