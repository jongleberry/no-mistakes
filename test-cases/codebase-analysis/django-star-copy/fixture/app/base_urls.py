from django.urls import path


def extra(request):
    pass


urlpatterns = [path("base/", extra)]
