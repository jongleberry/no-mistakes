import os


def pytest_runtest_setup(item):
    os.environ["TEST_NAME"] = item.name
