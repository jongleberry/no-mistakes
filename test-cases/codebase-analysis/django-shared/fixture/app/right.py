from django.urls import include, path

urlpatterns = [
    path("v/", include("child")),
]
