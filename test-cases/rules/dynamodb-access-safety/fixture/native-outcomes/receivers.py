from typing import Protocol

import boto3
from dispatch import RemoteStore


class Reader(Protocol):
    def get_item(self, **kwargs): ...


class Repository:
    def __init__(self, client):
        self.client = client


class InheritedStore(RemoteStore):
    pass


def read(direct, repo: Repository, inherited: InheritedStore, api: Reader,
         remote: RemoteStore, make_client, key):
    direct.get_item(TableName="receipts", Key=key)
    repo.client.get_item(TableName="receipts", Key=key)
    inherited.get_item(TableName="receipts", Key=key)
    api.get_item(TableName="receipts", Key=key)
    remote.get_item(TableName="receipts", Key=key)
    alias = remote
    alias.get_item(TableName="receipts", Key=key)
    built = make_client()
    built.get_item(TableName="receipts", Key=key)
    client = boto3.client("dynamodb")
    return client.get_item(TableName="receipts", Key=key)
