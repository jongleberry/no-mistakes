from django.db import migrations
from project.fields import SlugField


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Entry", fields=[("slug", SlugField())]),
    ]
