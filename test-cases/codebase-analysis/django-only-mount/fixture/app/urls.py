from django.urls import path, include

urlpatterns = [path(prefix(), include("child"))]
