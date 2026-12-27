from django.urls import path
from .empty import *
copy = [*urlpatterns, path("extra/", extra)]
urlpatterns = copy
