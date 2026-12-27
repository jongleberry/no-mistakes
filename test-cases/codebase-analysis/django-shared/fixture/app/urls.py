from django.urls import include, path

urlpatterns = [
    path("v/", include("first")),
    path("v/", include("second")),
]
