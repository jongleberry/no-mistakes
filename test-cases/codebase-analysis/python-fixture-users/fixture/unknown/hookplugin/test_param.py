from hookplugin.clock import now


def test_param(hookplugin_row):
    assert now() == 1
