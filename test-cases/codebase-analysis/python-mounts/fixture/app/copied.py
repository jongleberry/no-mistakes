from django.urls import include, path

urlpatterns = [path("copy/", copied)]
copy = [*urlpatterns]
urlpatterns = copy
