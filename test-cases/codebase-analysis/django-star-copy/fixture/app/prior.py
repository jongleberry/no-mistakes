from django.urls import path
from .base_urls import extra

urlpatterns = [path("prior/", extra)]
from .empty import *
urlpatterns += [path("extra/", extra)]
