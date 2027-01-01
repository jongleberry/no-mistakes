class Target:
    def send(self):
        return 1


class Proxy:
    def __getattr__(self, name):
        return getattr(Target(), name)


class Forward(Proxy):
    pass


class Wrapper:
    def __getattribute__(self, name):
        return getattr(Target(), name)


class Empty:
    pass


class Conditional:
    if enabled:
        def check(self):
            return 1

    try:
        def validate(self):
            return 2
    except Exception:
        pass
