from plugins.ledger import entries


def test_param(plugins_row):
    assert plugins_row not in entries()
