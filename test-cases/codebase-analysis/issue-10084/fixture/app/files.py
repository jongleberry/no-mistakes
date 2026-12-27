from django.urls import path

urlpatterns = [path("files/<path:name>/", download)]
urlpatterns.append(path("archive/<path:name>/raw/", download))
