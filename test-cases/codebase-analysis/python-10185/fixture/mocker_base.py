import pytest


class Base:
    @pytest.fixture(autouse=True)
    def fixture(self, mocker):
        self.tools = mocker
