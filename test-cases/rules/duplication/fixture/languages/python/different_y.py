def coordinate(point):
    match point:
        case Point(y=value):
            return value
        case _:
            return None
