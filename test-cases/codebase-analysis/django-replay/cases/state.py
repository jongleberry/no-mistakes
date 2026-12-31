from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.RunSQL("SELECT 1", state_operations=changes),
    ]
