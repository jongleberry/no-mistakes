import pytest


class TestInvoices:
    @pytest.fixture
    @staticmethod
    def invoice(db):
        return [db]

    def test_invoice(self, invoice):
        assert invoice == ["db"]
