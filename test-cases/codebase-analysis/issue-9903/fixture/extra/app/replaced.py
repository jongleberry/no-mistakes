router = SimpleRouter()
router.register("stale", StaleViewSet)
urlpatterns = router.urls + [path("old/", include("child"))]
shared = [path("named/", views.named)]
urlpatterns = shared
urlpatterns = urlpatterns + [path("v1/", include("services.api.shop.urls"))]
