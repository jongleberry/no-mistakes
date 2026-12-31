from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(
            name="Tree",
            fields=[
                ("parent", models.ForeignKey(to="shop.tree", null=True, on_delete=models.CASCADE)),
                ("name", models.CharField(max_length=None)),
                ("value", models.FloatField()),
                ("data", models.JSONField()),
                ("date", models.DateField()),
                ("created", models.DateTimeField()),
                ("key", models.UUIDField()),
                ("text", models.TextField()),
                ("active", models.BooleanField()),
            ],
        ),
        migrations.CreateModel(
            name="Late",
            fields=[
                ("parent", models.ForeignKey(to="shop.late", null=True, on_delete=models.CASCADE)),
                ("key", models.SmallAutoField(primary_key=True)),
            ],
        ),
    ]


unrelated = "Migration"
