from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(
            name="Item",
            fields=[
                ("id", models.AutoField(primary_key=True)),
                ("price", models.DecimalField(max_digits=8, decimal_places=2)),
                ("email", models.EmailField()),
                ("slug", models.SlugField(db_index=False)),
                ("url", models.URLField()),
                ("quantity", models.PositiveIntegerField()),
                ("large", models.PositiveBigIntegerField()),
                ("small", models.PositiveSmallIntegerField()),
                ("clock", models.TimeField()),
                ("elapsed", models.DurationField()),
                ("data", models.BinaryField()),
                ("address", models.GenericIPAddressField()),
                ("old_address", models.IPAddressField()),
                ("flag", models.NullBooleanField()),
                ("photo", models.ImageField()),
                ("path", models.FilePathField(max_length=120)),
                ("file", models.FileField()),
            ],
        ),
    ]
