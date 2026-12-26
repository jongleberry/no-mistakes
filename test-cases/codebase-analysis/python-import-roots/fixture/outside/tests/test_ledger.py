from ledger.entries import entries


def test_entries():
    assert entries() == []
