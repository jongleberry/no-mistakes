router = DefaultRouter()
router.register(r"orders", OrderViewSet, basename="orders")
urlpatterns = router.urls
