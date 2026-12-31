from django.db import migrations


def populate(apps, schema_editor):
    apps.get_model("shop", "Item").objects.update(code=0)


class Migration(migrations.Migration):
    dependencies = []
    operations = [migrations.RunPython(populate, migrations.RunPython.noop)]
