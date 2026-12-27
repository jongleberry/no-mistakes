from django.urls import path
from .base_urls import extra

urlpatterns = [path("second/", extra)]
