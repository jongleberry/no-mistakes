import boto3
db = boto3.client("dynamodb")
page = db.scan(TableName="Archive")
while "LastEvaluatedKey" in page:
    page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def export():
    page = db.scan(TableName="Archive")
    total = 0
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            total += page["Count"]
        except RuntimeError:
            raise
    return total


def limited():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", Limit=10, ExclusiveStartKey=page["LastEvaluatedKey"])


def once():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        break


def different_key():
    page = db.scan(TableName="Archive")
    while "Items" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def counted():
    page = db.scan(TableName="Archive")
    remaining = 3
    while "LastEvaluatedKey" in page and remaining:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        remaining -= 1


def manual_stop():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        if page["Count"] == 0:
            break
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def extend_before(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        items.extend(page["Items"])
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def extend_after(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        items.extend(page["Items"])


def iterate_before(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        for item in page["Items"]:
            items.append(item)
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def iterate_after(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            items.append(item)


def extend_before_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            items.extend(page["Items"])
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def extend_after_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            items.extend(page["Items"])
        except RuntimeError:
            raise


def iterate_before_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            for item in page["Items"]:
                items.append(item)
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def iterate_after_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            for item in page["Items"]:
                items.append(item)
        except RuntimeError:
            raise


def early_return(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            return items


def abort(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            raise RuntimeError()


def replace(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page = {}


def clear(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page.clear()


def remove_key(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            del page["LastEvaluatedKey"]


def overwrite_key(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page["LastEvaluatedKey"] = None


def skip(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            continue


def bind_item(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            for page in page["Items"]:
                items.append(page)
