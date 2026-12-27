patterns = []
urlpatterns = [path("published/", include(patterns))]
patterns.append(path("health/", views.health))
patterns = []
patterns.append(path("wrong/", views.wrong))
