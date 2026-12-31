from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(
            name="Item",
            fields=[("price", models.DecimalField(max_digits=precision(), decimal_places=2))],
        ),
    ]
