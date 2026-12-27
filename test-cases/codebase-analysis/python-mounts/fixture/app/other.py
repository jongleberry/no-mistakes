from django.urls import include, path

urlpatterns = [path(prefix(), include("child"))]
