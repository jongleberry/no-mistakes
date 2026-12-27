router = SimpleRouter()
router.register(dynamic, View)
urlpatterns = [path("a/", include("child"))] + [path("b/", include("child"))]
urlpatterns += [path("extra/", views.HomeView.as_view(template_name="home.html")), path("", include(router.urls)), unknown.urls]
if settings.DEBUG:
    urlpatterns += [path("debug", views.debug)]
    router.register("internal", Internal)
urlpatterns.append(path("health/", views.health))
urlpatterns.extend([path("ready/", views.ready)])
urlpatterns.extend(more)
from flask import Flask
app = Flask(__name__)
@app.get("/decorator")
def decorated(): pass
