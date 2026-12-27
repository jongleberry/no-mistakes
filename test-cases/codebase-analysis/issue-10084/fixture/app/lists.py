urlpatterns = []
result = [add_routes(urlpatterns)]
other = (add_routes(urlpatterns),)
urlpatterns.append(path("multiple/<int:a>-<int:b>", pair))
urlpatterns.append(path("custom/<sku:code>.json", custom))
