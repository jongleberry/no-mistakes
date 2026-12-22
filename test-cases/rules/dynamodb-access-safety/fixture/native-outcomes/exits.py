import logging

import boto3

client = boto3.client("dynamodb")


def stop(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            break


def skip(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            continue


def early(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            return


def empty(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            return None


def failure(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            return RuntimeError("delivery incomplete")


def forward(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            return response["UnprocessedItems"]


def abort(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            raise RuntimeError("delivery incomplete")


def record(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            logging.warning("delivery incomplete")


def delegate(groups, notify):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            notify(response["UnprocessedItems"])


def transform(groups, summarize):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response.get("UnprocessedItems"):
            return summarize(response["UnprocessedItems"])
