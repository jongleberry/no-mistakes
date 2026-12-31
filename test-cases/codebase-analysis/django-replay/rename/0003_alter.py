from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [("shop", "0002_rename")]
    operations = [
        migrations.AlterField(model_name="renamed", name="number", field=models.IntegerField(db_index=False)),
    ]
