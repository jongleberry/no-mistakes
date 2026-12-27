urlpatterns = [
    path("signup/", views.signup),
    re_path(r"^legacy/$", views.signup),
    path("inner/", include("shop.inner_urls")),
]
