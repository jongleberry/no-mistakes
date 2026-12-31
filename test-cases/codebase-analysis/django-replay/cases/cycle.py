from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [("shop", "cycle")]
    operations = [
        migrations.RunSQL("SELECT 1"),
    ]
