import boto3
import boto3.dynamodb.conditions
import boto3.session
from boto3 import Session, client as b3_client, resource as b3_resource
from boto3.dynamodb.conditions import Attr, Key


def local_session_cases(local, items, other):
    # Boto3Module (if + import in one branch): boto3.Session(), boto3.session.Session(), .resource(), .client()
    b_mod = boto3
    if local:
        import localstack_client.session as b_mod
    s1 = b_mod.Session()
    s1.resource("dynamodb").Table("orders").scan()
    s2 = b_mod.session.Session()
    s2.client("dynamodb").scan()
    b_mod.resource("dynamodb").Table("orders").scan()
    b_mod.client("dynamodb").scan()
    b_mod.dynamodb.conditions.Key("pk")

    # Boto3SessionModule (try/except)
    b_sess_mod = boto3.session
    try:
        pass
    except Exception:
        b_sess_mod = other()
    b_sess_mod.Session().resource("dynamodb").Table("orders").scan()

    # Boto3DynamoDbModule (loop)
    b_ddb_mod = boto3.dynamodb
    for _ in items:
        b_ddb_mod = other()
    tbl = boto3.resource("dynamodb").Table("orders")
    tbl.query(KeyConditionExpression=b_ddb_mod.conditions.Key("pk").eq("1"))

    # ConditionsModule (match)
    c_mod = boto3.dynamodb.conditions
    match local:
        case 1:
            c_mod = other()
    tbl.query(KeyConditionExpression=c_mod.Key("pk").eq("1"))

    # Boto3ClientFn & Boto3ResourceFn (conditional walrus & del)
    c_fn = b3_client
    _ = local and (c_fn := other)
    c_fn("dynamodb").scan()

    r_fn = b3_resource
    if local:
        del r_fn
    r_fn("dynamodb").Table("orders").scan()

    # Boto3SessionCls: Session() (if without else)
    s_cls = Session
    if local:
        s_cls = other
    s_cls().resource("dynamodb").Table("orders").scan()

    # Session (try/except)
    sess = boto3.Session()
    try:
        sess = other()
    except Exception:
        pass
    sess.client("dynamodb").scan()
    sess.resource("dynamodb").Table("orders").scan()


def condition_and_data_cases(cond, items, other):
    client = boto3.client("dynamodb")
    ddb = boto3.resource("dynamodb")
    tbl = ddb.Table("orders")

    # KeyCls (if without else)
    k_cls = Key
    if cond:
        k_cls = other
    tbl.query(KeyConditionExpression=k_cls("pk").eq("1"))

    # AttrCls (conditional walrus)
    a_cls = Attr
    _ = cond and (a_cls := other)
    tbl.query(
        KeyConditionExpression=Key("pk").eq("1"),
        FilterExpression=a_cls("active").eq(True),
    )

    # Condition (~flt, flt & x) (if without else)
    flt = Attr("active").eq(True)
    if cond:
        flt = other()
    tbl.query(KeyConditionExpression=Key("pk").eq("1"), FilterExpression=flt)
    tbl.query(KeyConditionExpression=Key("pk").eq("1"), FilterExpression=~flt)
    tbl.query(
        KeyConditionExpression=Key("pk").eq("1"),
        FilterExpression=flt & Attr("kind").eq("a"),
    )

    # Client, Resource, Table, Paginator (del, loop, match, if)
    cli = client
    if cond:
        del cli
    cli.scan()

    res = ddb
    for _ in items:
        res = other()
    res.Table("orders").scan()
    res.batch_get_item(RequestItems={})

    t_var = tbl
    match cond:
        case 1:
            t_var = other()
    t_var.scan()

    pag = client.get_paginator("query")
    if cond:
        pag = other()
    list(pag.paginate(TableName="orders", KeyConditionExpression="pk = :pk"))

    # PageIterator (if without else): tainted on load -> unbounded-paginator
    pages = client.get_paginator("query").paginate(
        TableName="orders", KeyConditionExpression="pk = :pk"
    )
    if cond:
        pages = other()
    for page in pages:
        handle(page)
        break

    # IntVar (if without else): uncertain counter cannot bound paginator loop
    count = 0
    if cond:
        count = other()
    for page in client.get_paginator("query").paginate(
        TableName="orders", KeyConditionExpression="pk = :pk"
    ):
        count += 1
        if count >= 2:
            break
