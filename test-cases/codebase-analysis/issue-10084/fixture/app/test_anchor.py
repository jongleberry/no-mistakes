from app import api, detail, files, resources


def test_configured():
    assert api.app and detail.urlpatterns and files.urlpatterns and resources.urlpatterns
