from django.urls import path
from .base_urls import *
urlpatterns = [path("local/", extra)]
copy = [*urlpatterns, path("extra/", extra)]
urlpatterns = copy
