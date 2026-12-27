urlpatterns = [path("old/", views.old)]
urlpatterns[:] = [path("slice/", views.replaced)]
