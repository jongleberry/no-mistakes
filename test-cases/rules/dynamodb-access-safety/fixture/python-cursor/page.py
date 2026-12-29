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
