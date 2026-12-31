from django.db import migrations, models


class Migration(migrations.Migration):
    dependencies = []
    operations = [
        migrations.RunSQL("CREATE TABLE a (id integer);\n\n\nCREATE TABLE b (id integer)"),
        migrations.CreateModel(
            name="Node",
            fields=[
                ("id", models.BigAutoField(primary_key=True, serialize=False)),
                ("slug", models.SlugField()),
                ("parent", models.ForeignKey(db_index=False, null=True, on_delete=models.CASCADE, to="shop.node")),
                ("links", models.ManyToManyField(to="shop.node")),
                ("rank", models.IntegerField()),
            ],
            options={
                "indexes": [models.Index(fields=["rank"], name="by_rank")],
                "constraints": [models.UniqueConstraint(fields=["slug", "rank"], name="pair")],
            },
        ),
        migrations.AddField(model_name="node", name="other", field=models.ForeignKey(db_index=False, null=True, on_delete=models.CASCADE, to="shop.node")),  # fk-index-allow
        migrations.AddIndex(model_name="node", index=models.Index(fields=["id"], name="by_id")),
        migrations.AddConstraint(model_name="node", constraint=models.CheckConstraint(condition=models.Q(rank__gte=0), name="valid_rank")),
        migrations.AlterField(model_name="node", name="rank", field=models.IntegerField(null=True)),
    ]
