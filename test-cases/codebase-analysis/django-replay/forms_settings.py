from settings import DATABASES, DEFAULT_AUTO_FIELD, SECRET_KEY

INSTALLED_APPS = ["audit", "shop"]
AUTH_USER_MODEL = "audit.Member"
MIGRATION_MODULES = {"audit": "accounts", "shop": "forms"}
