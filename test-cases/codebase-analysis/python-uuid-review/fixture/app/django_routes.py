from django.urls import path

urlpatterns = [
    path("django/plain/<uuid:id>/edit", django_view),
    path("django/plain/<uuid:id>", django_view),
    path("django/prefix/v-<uuid:id>/edit", django_view),
    path("django/prefix/v-<uuid:id>", django_view),
    path("django/suffix/<uuid:id>.json/edit", django_view),
    path("django/suffix/<uuid:id>.json", django_view),
]
