urlpatterns = [path("star/", include("from_star"))]
add_routes(urlpatterns)
result = add_routes(urlpatterns)
add_routes({"patterns": urlpatterns})
status: bool = register(patterns=urlpatterns)
