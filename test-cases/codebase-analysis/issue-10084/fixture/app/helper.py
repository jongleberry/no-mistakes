from django.urls import path


def add_routes(patterns):
    patterns.append(path("added/", added))


urlpatterns = []
result = {"added": add_routes(urlpatterns)}
