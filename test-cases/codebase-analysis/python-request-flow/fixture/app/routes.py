from django.urls import path

urlpatterns = [path("users/<str:id>/edit", view)]
