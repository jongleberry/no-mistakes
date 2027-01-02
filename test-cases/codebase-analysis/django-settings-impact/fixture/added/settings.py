INSTALLED_APPS = ["core"]
INSTALLED_APPS += ["shop"]
INSTALLED_APPS.append("billing")
INSTALLED_APPS.extend(("reports",))
INSTALLED_APPS.insert(0, "stock")
