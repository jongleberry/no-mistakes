from django.urls import path
from .base_urls import *
urlpatterns.extend([path("extra/", extra)])
