from django.urls import path

urlpatterns = [
    path("v1/users", view),
    path("api/v1/items/<str:id>", view),
]
