import django
from django.conf import settings
from django.test.runner import DiscoverRunner

settings.configure(INSTALLED_APPS=["shop", "other"], SECRET_KEY="fixture")
django.setup()
DiscoverRunner().run_tests(["tests"])


def test_configuration():
    assert settings.configured
