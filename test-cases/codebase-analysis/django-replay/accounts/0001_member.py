from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.CreateModel(
            name="Member",
            fields=[("id", models.AutoField(primary_key=True))],
            options={"db_table": "members"},
        ),
    ]
