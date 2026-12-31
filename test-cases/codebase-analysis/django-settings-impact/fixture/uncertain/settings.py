import os

INSTALLED_APPS = ["core"]
INSTALLED_APPS.append(os.environ["EXTRA_APP"])
INSTALLED_APPS += ["other"]
