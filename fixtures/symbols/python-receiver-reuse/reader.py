from meters import Sensor


def sample(device: Sensor):
    return device.read(), device.reset()


def unknown(device):
    return device.read()
