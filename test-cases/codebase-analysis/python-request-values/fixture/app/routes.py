from django.urls import path
urlpatterns = [path("users/<str:id>/edit", view), path("health", view), path("users", view)]
