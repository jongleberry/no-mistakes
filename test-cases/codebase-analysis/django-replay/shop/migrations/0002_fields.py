from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = [("shop", "0001_initial")]
    operations = [
        migrations.AddField(model_name="item", name="extra", field=models.IntegerField(null=True)),
        migrations.AlterField(model_name="item", name="extra", field=models.BigIntegerField(null=True)),
        migrations.RenameField(model_name="item", old_name="extra", new_name="amount"),
        migrations.AddIndex(model_name="item", index=models.Index(fields=["amount"], name="item_amount")),
        migrations.AddConstraint(model_name="item", constraint=models.CheckConstraint(condition=models.Q(score__gte=0), name="score_positive")),
        migrations.AddConstraint(model_name="item", constraint=models.UniqueConstraint(fields=["score", "amount"], name="score_amount")),
    ]
