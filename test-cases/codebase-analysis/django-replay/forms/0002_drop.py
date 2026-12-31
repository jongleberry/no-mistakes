from django.db import migrations


class Migration(migrations.Migration):
    dependencies = [("shop", "0001_entry")]
    operations = [
        migrations.AlterUniqueTogether(name="entry", unique_together=set()),
    ]
