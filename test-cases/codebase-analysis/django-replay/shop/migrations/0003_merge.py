from django.db import migrations


class Migration(migrations.Migration):
    dependencies = [("shop", "0002_fields"), ("shop", "0002_table")]
    operations = [
        migrations.RemoveConstraint(model_name="item", name="score_amount"),
        migrations.RemoveIndex(model_name="item", name="item_amount"),
        migrations.RemoveField(model_name="item", name="amount"),
        migrations.RunSQL('CREATE INDEX duplicate_score ON shop_item (score)'),
    ]
