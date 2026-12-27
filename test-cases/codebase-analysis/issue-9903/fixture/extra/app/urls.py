router = SimpleRouter()
router.register(dynamic, View)
urlpatterns = (path("a/", include("child")),) + [path("b/", include("child"))]
urlpatterns += [path("extra/", views.extra), path("", include(router.urls)), unknown.urls]
