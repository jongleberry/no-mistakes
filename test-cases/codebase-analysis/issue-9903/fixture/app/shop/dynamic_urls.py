urlpatterns = [
    re_path(r"^(one|two)/$", views.signup),
    path(prefix, views.signup),
    path("external/", include("missing.urls")),
]
