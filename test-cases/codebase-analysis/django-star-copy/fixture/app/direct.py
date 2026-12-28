from django.urls import path
from .base_urls import *
urlpatterns = [*urlpatterns, path("extra/", extra)]
