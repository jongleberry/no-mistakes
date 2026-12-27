router = DefaultRouter()
router.register("", RemoteViewSet, basename="remote")
urlpatterns = router.urls
