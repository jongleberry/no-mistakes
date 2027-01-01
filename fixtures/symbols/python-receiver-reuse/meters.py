class Meter:
    def read(self):
        return 1

    def reset(self):
        return 0


class Sensor(Meter):
    pass


class Clock:
    def read(self):
        return 2
