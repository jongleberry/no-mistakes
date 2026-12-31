from django.conf import settings
from django.db import migrations


class Migration(migrations.Migration):
    dependencies = [migrations.swappable_dependency(settings.WAGTAIL_PAGE_MODEL)]
    operations = []
