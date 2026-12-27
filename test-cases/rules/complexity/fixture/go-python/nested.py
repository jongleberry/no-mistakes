def choose(items, transform=lambda x: x and x > 0):
    for item in items:
        if item is None:
            continue
        elif item > 0:
            return transform(item)
    return lambda x: x if x else 0

def factory(flag):
    class Selection(Left if flag else Right):
        pass
    return Selection

def fallback(value):
    match value:
        case 1:
            return 1
        case other:
            return other

def annotated(flag):
    value: (int if flag else str) = 1
    return value

def class_annotation(flag):
    class Record:
        value: (int if flag else str)
    return Record
