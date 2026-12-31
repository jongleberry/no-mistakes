from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(
            name="Category",
            fields=[
                ("id", models.BigAutoField(primary_key=True, serialize=False)),
                ("code", models.IntegerField(db_column="code")),
                ("parent", models.ForeignKey(db_column="parent_id", null=True, on_delete=models.CASCADE, to="shop.category")),
            ],
        ),
        migrations.RenameField(model_name="category", old_name="code", new_name="number"),
        migrations.RenameField(model_name="category", old_name="parent", new_name="ancestor"),
    ]
