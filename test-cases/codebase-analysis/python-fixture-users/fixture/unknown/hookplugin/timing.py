from hookplugin.clock import now


def pytest_runtest_setup(item):
    item.started = now()
