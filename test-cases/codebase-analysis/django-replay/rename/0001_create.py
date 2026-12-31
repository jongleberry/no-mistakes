from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Parent", fields=[("id", models.AutoField(primary_key=True))]),
        migrations.CreateModel(name="Child", fields=[
            ("id", models.AutoField(primary_key=True)),
            ("parent", models.ForeignKey(to="shop.parent", on_delete=models.CASCADE, db_index=False)),
            ("code", models.IntegerField(db_index=True)),
            ("discard", models.IntegerField(db_index=True)),
        ]),
        migrations.RenameModel(old_name="Child", new_name="Renamed"),
        migrations.RemoveField(model_name="renamed", name="discard"),
    ]
