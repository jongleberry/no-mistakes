patterns: list = [path("initial/", views.initial)]
alias = patterns
urlpatterns: list = alias
patterns.append(path("after/", views.after))
other = urlpatterns
other.extend([path("through/", views.through)])
patterns = []
patterns.append(path("detached/", views.detached))
if settings.DEBUG:
    alias.append(path("conditional/", views.conditional))
