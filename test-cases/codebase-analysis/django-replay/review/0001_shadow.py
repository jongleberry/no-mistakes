from django.db import migrations
from django.db.models import IntegerField

IntegerField = custom_field


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Entry", fields=[("code", IntegerField())]),
    ]
