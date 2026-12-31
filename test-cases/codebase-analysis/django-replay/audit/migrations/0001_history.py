from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [("shop", "0003_merge")]
    operations = [
        migrations.CreateModel(
            name="Log",
            fields=[
                ("id", models.SmallAutoField(primary_key=True)),
                ("item", models.OneToOneField(to="shop.item", on_delete=models.CASCADE)),
                ("stamp", models.DateTimeField()),
                ("day", models.DateField(null=True)),
                ("event", models.UUIDField()),
                ("weight", models.FloatField()),
                ("data", models.JSONField()),
                ("code", models.CharField(max_length=50, unique=True)),
                ("description", models.TextField(db_index=True)),
                ("active", models.BooleanField(db_column="is_active")),
            ],
            options={
                "db_table": "history",
                "ordering": ["day"],
                "indexes": [models.Index(fields=["-stamp"], name="history_stamp")],
            },
        ),
    ]
