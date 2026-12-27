from django.urls import path
from .base_urls import *
from .second import *
copy = [*urlpatterns, path("extra/", extra)]
urlpatterns = copy
