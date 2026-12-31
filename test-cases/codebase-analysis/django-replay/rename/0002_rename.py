from django.db import migrations


class Migration(migrations.Migration):
    dependencies = [("shop", "0001_create")]
    operations = [
        migrations.RenameField(model_name="renamed", old_name="code", new_name="number"),
    ]
