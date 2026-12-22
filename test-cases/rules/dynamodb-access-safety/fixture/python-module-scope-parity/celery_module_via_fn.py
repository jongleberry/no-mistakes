import os
from celery import Celery
from django.db.transaction import atomic
from example.db import atomic as alt_atomic


def make_ctx():
    return object()


def make_fake():
    return object()


def should_retry():
    return False


mode = os.environ.get("MODE", "")
endpoints = os.environ.get("ENDPOINTS", "").split(",")

# 1. if without else (re-bound tx boundary + local app override)
if os.environ.get("USE_ALT_TX"):
    from example.db import atomic

app = Celery("shop")
if os.environ.get("IS_OFFLINE"):
    app = Celery("shop-local")


@app.task
def send_receipt():
    return None


# 2. if / elif / else
if mode == "local":
    tx_branch = atomic
    app_branch = Celery("branch-local")
elif mode == "stage":
    tx_branch = alt_atomic
    app_branch = Celery("branch-stage")
else:
    tx_branch = atomic
    app_branch = Celery("branch-prod")

# 3. for (possibly empty pre-bound + non-empty)
tx_for = atomic
app_for = Celery("for-init")
for _ in endpoints:
    tx_for = alt_atomic
    app_for = Celery("for-next")

for _ in ["http://localhost:8000"]:
    tx_for_ne = atomic
    app_for_ne = Celery("for-ne")

# 4. while
tx_while = atomic
app_while = Celery("while-init")
while should_retry():
    tx_while = alt_atomic
    app_while = Celery("while-next")

# 5. try / except / finally
try:
    tx_try = atomic
    app_try = Celery("try-a")
except RuntimeError:
    tx_try = alt_atomic
    app_try = Celery("try-b")
finally:
    tx_fin = atomic
    app_fin = Celery("fin")

# 6. with
with make_ctx():
    tx_with = atomic
    app_with = Celery("with")

# 7. match (exhaustive)
match mode:
    case "local":
        tx_match = atomic
        app_match = Celery("match-local")
    case _:
        tx_match = alt_atomic
        app_match = Celery("match-default")

# 8. partial branch binding unrelated value
app_mixed = Celery("shop")
if os.environ.get("USE_FAKE"):
    app_mixed = make_fake()


def run_checks():
    with atomic():
        send_receipt.delay()
        app.send_task("orders.offline")
    with tx_branch():
        app_branch.send_task("orders.branch")
    with tx_for():
        app_for.send_task("orders.for")
    with tx_for_ne():
        app_for_ne.send_task("orders.for_ne")
    with tx_while():
        app_while.send_task("orders.while")
    with tx_try():
        app_try.send_task("orders.try")
    with tx_fin():
        app_fin.send_task("orders.fin")
    with tx_with():
        app_with.send_task("orders.with")
    with tx_match():
        app_match.send_task("orders.match")
    with atomic():
        app_mixed.send_task("orders.mixed")
