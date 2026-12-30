class NestedOverwrite:
    def total(self):
        return 1

    class total:
        pass

    def use(self):
        return self.total()


class WalrusOverwrite:
    def total(self):
        return 1

    if (total := None) is None:
        pass

    def use(self):
        return self.total()


class ImportOverwrite:
    def total(self):
        return 1

    import total

    def use(self):
        return self.total()


class LoopOverwrite:
    def total(self):
        return 1

    for total in [None]:
        pass

    def use(self):
        return self.total()


class WithOverwrite:
    def total(self):
        return 1

    with open(__file__) as total:
        pass

    def use(self):
        return self.total()


class ExceptOverwrite:
    def total(self):
        return 1

    try:
        raise ValueError()
    except ValueError as total:
        pass

    def use(self):
        return self.total()


class MatchOverwrite:
    def total(self):
        return 1

    match {"total": None}:
        case {"total": total}:
            pass

    def use(self):
        return self.total()
