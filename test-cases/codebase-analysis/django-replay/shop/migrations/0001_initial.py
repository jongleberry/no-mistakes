from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(name="Tag", fields=[
            ("id", models.BigAutoField(primary_key=True)),
            ("code", models.IntegerField(unique=True)),
        ]),
        migrations.CreateModel(name="Item", fields=[
            ("id", models.BigAutoField(primary_key=True)),
            ("tag", models.ForeignKey(to="shop.tag", on_delete=models.CASCADE)),
            ("tags", models.ManyToManyField(to="shop.tag")),
            ("score", models.IntegerField(db_index=True)),
        ]),
        migrations.CreateModel(name="Temporary", fields=[("id", models.AutoField(primary_key=True))]),
    ]
