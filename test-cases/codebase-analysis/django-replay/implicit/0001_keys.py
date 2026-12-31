from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Owner", fields=[("code", models.IntegerField())]),
        migrations.CreateModel(name="Item", fields=[("owner", models.ForeignKey(to="shop.owner", on_delete=models.CASCADE, db_index=False))]),
    ]
