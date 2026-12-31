from django.conf import settings
from django.db import migrations, models
from django.db.models import ForeignKey, SlugField as Slug
from django.db.models.fields import IntegerField


class Migration(migrations.Migration):
    dependencies = [migrations.swappable_dependency(settings.AUTH_USER_MODEL)]
    operations = [
        migrations.CreateModel(
            name="Entry",
            fields=[
                ("id", IntegerField(primary_key=True)),
                ("slug", Slug()),
                ("owner", ForeignKey(to=settings.AUTH_USER_MODEL, on_delete=models.CASCADE)),
            ],
            options={"default_permissions": []},
        ),
        migrations.AlterUniqueTogether(name="entry", unique_together={("owner", "slug")}),
        migrations.AlterModelOptions(name="entry", options={"verbose_name": "entry"}),
        migrations.RunPython(migrations.RunPython.noop),
    ]
