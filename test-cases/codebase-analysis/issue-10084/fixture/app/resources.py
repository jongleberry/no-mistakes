from rest_framework.routers import SimpleRouter

router = SimpleRouter()
alias = router
alias.register("orders", OrderViewSet)
urlpatterns = router.urls
alias = SimpleRouter()
alias.register("private", OtherViewSet)
