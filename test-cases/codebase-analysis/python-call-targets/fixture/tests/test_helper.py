from shop import helpers


class Recorder:
    def setattr(self, *args):
        pass


def test_helper():
    helpers.test_record(Recorder())
