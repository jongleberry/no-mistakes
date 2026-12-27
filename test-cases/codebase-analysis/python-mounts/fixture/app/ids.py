from django.urls import include, path

urlpatterns = [path("ids/<uuid:id>/", detail), path("file/<uuid:id>.json", download)]
