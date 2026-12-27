def choose(items, transform=lambda x: x and x > 0):
    for item in items:
        if item is None:
            continue
        elif item > 0:
            return transform(item)
    return lambda x: x if x else 0
