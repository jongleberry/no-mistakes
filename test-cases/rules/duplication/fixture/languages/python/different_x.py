def coordinate(point):
    match point:
        case Point(x=value):
            return value
        case _:
            return None
