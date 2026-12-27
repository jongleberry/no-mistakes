from django.urls import path

urlpatterns = [
    path("api/v1/items/<str:id>", view),
]
