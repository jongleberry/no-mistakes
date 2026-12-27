from celery import current_app
from django.db import transaction
from proj.celery import app, shared_task as imported


@app.task(bind=True)
def from_app(self):
    with transaction.atomic():
        self.delay()
        self.apply_async()
        self.retry()


@imported(bind=True)
def from_export(self):
    with transaction.atomic():
        self.delay()


@current_app.task(bind=SETTING)
def dynamic(self):
    with transaction.atomic():
        self.retry()


if SETTING:
    app = None
    imported = None


@app.task(bind=True)
def conditional(self):
    with transaction.atomic():
        self.delay()


@imported(bind=True)
def conditional_export(self):
    with transaction.atomic():
        self.retry()


@current_app.task(bind=False)
def unbound(argument):
    with transaction.atomic():
        argument.delay()


def register():
    from proj.celery import task

    @task(bind=True)
    def renamed(self):
        with transaction.atomic():
            self.delay()
