router = SimpleRouter()
router.register(dynamic, View)
urlpatterns = (path("a/", include("child")),) + [path("b/", include("child"))]
urlpatterns += [path("extra/", views.HomeView.as_view(template_name="home.html")), path("", include(router.urls)), unknown.urls]
if settings.DEBUG:
    urlpatterns += [path("debug", views.debug)]
    router.register("internal", Internal)
