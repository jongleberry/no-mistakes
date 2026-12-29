import pytest as p
import os

FLAG = os.getenv("FLAG")
mode = int(os.getenv("MODE", "2"))

@p.mark.skip
def test_a(): pass

if FLAG:
    test_a = None
    del test_a

@p.mark.skip
def test_control(): pass

match mode:
    case 1:
        p = None
    case 2:
        @p.mark.skip
        def test_later(): pass
import pytest as peer

match mode:
    case 1:
        pass
    case 2:
        @peer.mark.skip
        def test_peer(): pass
