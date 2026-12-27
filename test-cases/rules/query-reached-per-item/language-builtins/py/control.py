from db import query as lookup


def format_item(value):
    return str(value).strip()


def helper(value):
    return lookup(value)


def process(values, receiver):
    parts = []
    tags = {0}
    more = set()
    data: dict = {}
    prefix = "id"
    for value in values:
        parts.append(str(value))
        tags.add(value)
        more.add(value)
        format_item(value)
        data.get(value)
        prefix.upper()
        ",".join(parts)
        len(values)
        lookup(value)
        helper(value)
        receiver.append(value)


def shadow(values, str, lookup, set):
    tags = set()
    out = []
    out = values
    for value in values:
        str(value)
        tags.add(value)
        out.append(value)
        lookup(value)


def labels(values):
    return list(map(str, values))
