import os
import boto3
from boto3.dynamodb.conditions import Key


def make_ctx():
    return object()


def make_fake():
    return object()


def should_retry():
    return False


mode = os.environ.get("MODE", "")
endpoints = os.environ.get("ENDPOINTS", "").split(",")

# 1. if without else (local override)
dynamodb = boto3.resource("dynamodb")
if os.environ.get("IS_OFFLINE"):
    dynamodb = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
orders = dynamodb.Table("orders")

# 2. if / elif / else
if mode == "local":
    ddb_branch = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
elif mode == "stage":
    ddb_branch = boto3.resource("dynamodb", region_name="us-west-2")
else:
    ddb_branch = boto3.resource("dynamodb")

# 3. for (possibly empty pre-bound + non-empty)
ddb_for = boto3.resource("dynamodb")
for url in endpoints:
    ddb_for = boto3.resource("dynamodb", endpoint_url=url)

for url in ["http://localhost:8000"]:
    ddb_for_ne = boto3.resource("dynamodb", endpoint_url=url)

# 4. while
ddb_while = boto3.resource("dynamodb")
while should_retry():
    ddb_while = boto3.resource("dynamodb", region_name="us-east-1")

# 5. try / except / finally
try:
    ddb_try = boto3.resource("dynamodb", region_name="us-east-1")
except RuntimeError:
    ddb_try = boto3.resource("dynamodb", region_name="us-west-2")
finally:
    ddb_fin = boto3.resource("dynamodb")

# 6. with
with make_ctx():
    ddb_with = boto3.resource("dynamodb")

# 7. match (exhaustive)
match mode:
    case "local":
        ddb_match = boto3.resource("dynamodb", endpoint_url="http://localhost:8000")
    case _:
        ddb_match = boto3.resource("dynamodb")

# 8. partial branch binding unrelated value
ddb_mixed = boto3.resource("dynamodb")
if os.environ.get("USE_FAKE"):
    ddb_mixed = make_fake()


def run_checks():
    orders.query(KeyConditionExpression=Key("pk").eq("1"))
    orders.scan()
    ddb_branch.Table("orders").scan()
    ddb_for.Table("orders").scan()
    ddb_for_ne.Table("orders").scan()
    ddb_while.Table("orders").scan()
    ddb_try.Table("orders").scan()
    ddb_fin.Table("orders").scan()
    ddb_with.Table("orders").scan()
    ddb_match.Table("orders").scan()
    ddb_mixed.Table("orders").query(KeyConditionExpression=Key("pk").eq("1"))
