from app.support import patch


def test_export():
    with patch("redis_reexport.get"):
        pass
