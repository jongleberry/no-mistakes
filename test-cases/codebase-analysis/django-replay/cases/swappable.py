from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Item", fields=[("user", models.ForeignKey(to=settings.AUTH_USER_MODEL, on_delete=models.CASCADE))]),
    ]
