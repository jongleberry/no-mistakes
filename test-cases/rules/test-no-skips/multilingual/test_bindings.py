import sys
import pytest as pt

if sys.platform == "win32":
    pt.skip("platform", allow_module_level=True)

pt = Client()

def test_client():
    pt.skip("application method")

def test_local():
    import pytest as pt
    pt.skip("local alias")

def test_direct():
    from pytest import skip as pause
    pause("direct import")

def test_no_leak(pause):
    pause("application fixture")
