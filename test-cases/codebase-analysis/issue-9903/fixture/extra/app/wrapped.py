router = SimpleRouter()
if settings.DEBUG:
    router.register("internal", Internal)
for item in things:
    router.register(*item)
urlpatterns = router.urls
urlpatterns += [path("plain/", views.plain)]
urlpatterns = format_suffix_patterns(urlpatterns)
urlpatterns += i18n_patterns(path("local/", views.local))
urlpatterns += [path("namespaced/", include(("child", "shop")))]
urlpatterns += [path("decorators/", include("only"))]
urlpatterns += [re_path("^prefix/", views.prefix), re_path("suffix/$", views.suffix)]
patterns = []
if settings.DEBUG:
    patterns.append(path("conditional/", views.extra))
urlpatterns += patterns
