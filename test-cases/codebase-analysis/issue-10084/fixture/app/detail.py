from django.urls import path

urlpatterns = [path("item/<int:pk>.json", detail)]
urlpatterns.append(path("article/v-<slug:key>.html", detail))
urlpatterns.append(path("raw/<name>.txt", detail))
