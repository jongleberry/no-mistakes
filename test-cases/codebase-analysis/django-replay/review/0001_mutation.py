from django.db import migrations


class Migration(migrations.Migration):
    dependencies = []
    operations = []


Migration.operations.append(migrations.RunPython(migrations.RunPython.noop))
