router = SimpleRouter()
router.register("stale", StaleViewSet)
urlpatterns = router.urls + [path("old/", include("child"))]
shared = [path("named/", views.named)]
urlpatterns = shared
urlpatterns = urlpatterns + [path("v1/", include("services.api.shop.urls"))]
patterns = []
patterns.append(path("added/", views.added))
patterns.extend([path("extended/", views.extended)])
patterns += [path("more/", views.more)]
urlpatterns += patterns
items = SimpleRouter()
items.register("", ItemViewSet, basename="items")
urlpatterns += [path("items/", include(items.urls)), path("remote/", include("nested"))]
