try:
    import pytest as pt
except ImportError:
    raise

try:
    import pytest as maybe
except ImportError:
    import client as maybe

def test_offline():
    pt.skip("offline")

def test_application():
    maybe.skip("not proven")

if use_alias:
    from pytest import skip as pause
else:
    from pytest import skip as pause

def test_consistent():
    pause("both branches")

if use_client:
    import client as pt_client
else:
    import pytest as pt_client

def test_unproven():
    pt_client.skip("not proven")
