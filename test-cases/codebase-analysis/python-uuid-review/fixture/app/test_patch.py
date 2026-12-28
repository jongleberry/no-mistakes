def replace_routes(patcher):
    patcher.setattr("django_routes.urlpatterns", [])


def test_patch(monkeypatch):
    replace_routes(monkeypatch)
