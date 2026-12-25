import boto3
from boto3.dynamodb.conditions import Attr, Key

table = boto3.resource("dynamodb").Table("orders")
client = boto3.client("dynamodb")

NO_FILTER = None
configured_filter = None


def configure(expression):
    global configured_filter
    configured_filter = expression


def parameter(pk, filter_expr):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def default_none_parameter(pk, filter_expr=None):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def local_variable(pk):
    filter_expr = "order_status = :status"
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def attr_variable(pk):
    filter_expr = Attr("status").eq("open")
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def function_call(pk, build_filter):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=build_filter())


def conditional(pk, open_only):
    return table.query(
        KeyConditionExpression=Key("pk").eq(pk),
        FilterExpression=Attr("status").eq("open") if open_only else None,
    )


def none_then_assigned(pk, open_only):
    filter_expr = None
    if open_only:
        filter_expr = "order_status = :status"
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def member(pk, options):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=options.filter)


def rebound_by_another_function(pk):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=configured_filter)


def paginator(pk, filter_expr):
    pages = client.get_paginator("query")
    return pages.paginate(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        FilterExpression=filter_expr,
        PaginationConfig={"MaxItems": 25},
    )


def clean_explicit_none(pk):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=None)


def clean_local_none(pk):
    filter_expr = None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def clean_module_none(pk):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=NO_FILTER)


def clean_none_on_every_path(pk, flag):
    if flag:
        filter_expr = None
    else:
        filter_expr = None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=filter_expr)


def clean_no_filter(pk):
    return table.query(KeyConditionExpression=Key("pk").eq(pk))


def clean_sort_key(pk, filter_expr):
    return table.query(
        KeyConditionExpression=Key("pk").eq(pk) & Key("sk").begins_with("order#"),
        FilterExpression=filter_expr,
    )


def clean_paginator_none(pk):
    pages = client.get_paginator("query")
    return pages.paginate(
        TableName="orders",
        KeyConditionExpression="pk = :pk",
        FilterExpression=None,
        PaginationConfig={"MaxItems": 25},
    )


def formatted(pk, field):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=f"{field} > :min")


def joined(pk, parts):
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=" AND ".join(parts))


def clean_unknown_key_condition(condition, filter_expr):
    return table.query(KeyConditionExpression=condition, FilterExpression=filter_expr)


def clean_scan(filter_expr):
    return table.scan(FilterExpression=filter_expr)


def none_set_by_declaring_function(pk):
    global configured_filter
    configured_filter = None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=configured_filter)


def owner_none_set_by_nested_function(pk):
    chosen = None

    def choose():
        nonlocal chosen
        chosen = "order_status = :status"

    choose()
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=chosen)


def owner_none_set_by_method(pk):
    picked = None

    class Chooser:
        def choose(self):
            nonlocal picked
            picked = "order_status = :status"

    Chooser().choose()
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=picked)


def unpacked_value(pk):
    first, second = None, "order_status = :status"
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=second)


def unpacked_call(pk, build_filters):
    first, second = build_filters()
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=first)


def clean_local_none_of_global_name(pk):
    configured_filter = None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=configured_filter)


def clean_local_none_of_nonlocal_name(pk):
    chosen = None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=chosen)


def clean_none_beside_inner_owner(pk):
    shadowed = None

    def middle():
        shadowed = ""

        def choose():
            nonlocal shadowed
            shadowed = "order_status = :status"

        choose()

    middle()
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=shadowed)


def clean_unpacked_none(pk):
    first, second = None, None
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=first)


def clean_nested_unpacked_none(pk):
    [first, (second, third)] = None, (None, None)
    return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=third)


def closure_before_assignment(pk, value):
    late = None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    late = value
    return run()


def lambda_before_assignment(pk, value):
    late = None
    run = lambda: table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)
    late = value
    return run()


def method_before_assignment(pk, value):
    late = None

    class Runner:
        def run(self):
            return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    if value:
        late = value
    return Runner().run()


def deep_closure_before_unpacking(pk, pair):
    late = None

    def outer():
        def run():
            return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

        return run()

    late, rest = pair
    return outer(), rest


module_late = None
run_module = lambda pk: table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=module_late)
module_late = "order_status = :status"


def clean_closure_never_assigned(pk):
    late = None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    late = None
    return run()


def clean_closure_after_reset(pk, value):
    late = value
    print(late)
    late = None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    return run()


def clean_closure_beside_same_name(pk, values):
    late = None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    def other():
        late = "order_status = :status"
        return late

    return run(), other(), [late for late in values], (lambda late: late)


def clean_read_before_assignment(pk, value):
    late = None
    first = table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)
    late = value
    return first, late


def closure_before_partly_unpacked_none(pk, value):
    late, other = None, None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    late, other = value, None
    return run(), other


def generator_before_assignment(keys, value):
    late = None
    pages = (table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late) for pk in keys)
    late = value
    return list(pages)


def generator_condition_before_assignment(keys, value):
    late = None
    pages = (
        pk
        for pk in keys
        if table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)["Items"]
    )
    late = value
    return list(pages)


def clean_closure_before_unpacked_none(pk):
    late = None

    def run():
        return table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)

    late, other = None, None
    return run(), other


def clean_list_before_assignment(keys, value):
    late = None
    pages = [table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late) for pk in keys]
    late = value
    return pages, late


def clean_generator_source(pk, value):
    late = None
    items = (
        item
        for item in table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late)["Items"]
    )
    late = value
    return items, late


def clean_generator_in_call(keys, value):
    late = None
    pages = list(table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late) for pk in keys)
    late = value
    return pages, late


def clean_generator_in_loop(keys, value):
    late = None
    for page in (table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late) for pk in keys):
        print(page)
    late = value
    return late


def clean_generator_never_assigned(keys):
    late = None
    return (table.query(KeyConditionExpression=Key("pk").eq(pk), FilterExpression=late) for pk in keys)
