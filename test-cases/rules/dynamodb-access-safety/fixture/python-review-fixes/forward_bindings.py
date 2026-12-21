def call_late_tasks():
    with atomic():
        late_receipt.delay()
        late_app.send_task("audit.log")
        late_app_task.delay()
        late_ext_task.delay()


def param_shadows_late_task(late_receipt):
    with atomic():
        late_receipt.delay()


def local_shadows_late_task():
    late_receipt = LocalObj()
    with atomic():
        late_receipt.delay()


def outer_shadow(late_receipt):
    def inner():
        with atomic():
            late_receipt.delay()

    return inner


def read_late_ddb():
    late_client.scan(TableName="orders")
    late_table.scan()
    late_ann_table.scan()


def param_shadows_late_ddb(late_client, late_table):
    late_client.scan()
    late_table.scan()


def local_shadows_late_ddb():
    late_client = LocalObj()
    late_client.scan()


def rebound_late_ddb_clean():
    rebound_client.scan()
    aug_client.scan()
    del_client.scan()


class LateOrderRepo:
    def list_all(self):
        late_client.scan(TableName="orders")
        late_table.scan()


class CleanRepo:
    def list_all(self, late_client):
        late_client.scan()


from django.db.transaction import atomic


class LateOrderService:
    def run(self):
        with atomic():
            late_receipt.delay()

    @atomic
    def run_decorated(self):
        late_app_task.delay()


class LocalObj:
    def delay(self):
        return None

    def scan(self):
        return None


import boto3
from celery import Celery, shared_task
from proj.celery import app as ext_app

late_app = Celery("shop")


@shared_task
def late_receipt():
    return None


@late_app.task
def late_app_task():
    return None


@ext_app.task
def late_ext_task():
    return None


late_client = boto3.client("dynamodb")
late_table = boto3.resource("dynamodb").Table("orders")
late_ann_table: object = boto3.resource("dynamodb").Table("orders")

rebound_client = boto3.client("dynamodb")
rebound_client = LocalObj()

aug_client = boto3.client("dynamodb")
aug_client += 1

del_client = boto3.client("dynamodb")
del del_client
