class MemberStatementWrites:
    def assigned(self):
        return 1

    def annotated(self):
        return 1

    def augmented(self):
        return 1

    def deleted(self):
        return 1

    def tuple_first(self):
        return 1

    def list_second(self):
        return 1

    def starred(self):
        return 1

    def aliased_import(self):
        return 1

    def from_import(self):
        return 1

    def for_target(self):
        return 1

    def if_else(self):
        return 1

    def for_else(self):
        return 1

    def while_method(self):
        return 1

    def loop_else(self):
        return 1

    def try_else(self):
        return 1

    def try_finally(self):
        return 1

    def sequence_capture(self):
        return 1

    def star_capture(self):
        return 1

    def as_capture(self):
        return 1

    def mapping_capture(self):
        return 1

    def rest_capture(self):
        return 1

    def class_capture(self):
        return 1

    assigned = None
    annotated: object = None
    augmented = 0
    augmented += 1
    import os as aliased_import
    from math import sqrt as from_import
    tuple_first, [list_second, *starred] = None, [None, None]
    starred[0] = None
    del deleted

    if False:
        pass
    elif False:
        pass
    else:
        def if_else(self):
            return 2

    for for_target in []:
        pass
    else:
        def for_else(self):
            return 2

    while False:
        def while_method(self):
            return 2
    else:
        def loop_else(self):
            return 2

    with open(__file__):
        pass

    try:
        pass
    except ValueError:
        pass
    else:
        def try_else(self):
            return 2
    finally:
        def try_finally(self):
            return 2

    match [1, 2]:
        case [sequence_capture, *star_capture]:
            pass

    match []:
        case [*_]:
            pass

    match [1]:
        case [1] as as_capture:
            pass

    match 3:
        case _:
            pass

    match {"value": 1, "rest": 2}:
        case {"value": mapping_capture, **rest_capture}:
            pass

    class PatternInput:
        def __init__(self, value):
            self.value = value

    match PatternInput(1):
        case PatternInput(value=class_capture):
            pass

    match 1:
        case 1 | 2:
            pass

    match None:
        case None:
            pass


class InvalidGetitemLongBody:
    def __class_getitem__(cls, item):
        item = item
        return cls


class InvalidGetitemNoParameter:
    def __class_getitem__():
        return None
