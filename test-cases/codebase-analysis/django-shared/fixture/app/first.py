from django.urls import include, path

urlpatterns = [
    path("v/", include("left")),
    path("v/", include("right")),
]
