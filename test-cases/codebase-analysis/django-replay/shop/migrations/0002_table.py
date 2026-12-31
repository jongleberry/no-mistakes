from django.db import migrations


class Migration(migrations.Migration):
    dependencies = [("shop", "0001_initial")]
    operations = [
        migrations.RenameModel(old_name="Temporary", new_name="Old"),
        migrations.DeleteModel(name="Old"),
    ]
