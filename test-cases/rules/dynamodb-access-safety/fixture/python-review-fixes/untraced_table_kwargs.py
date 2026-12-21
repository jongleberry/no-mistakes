from app.db import table


def untraced_table_positive():
    table.get_item(Key={"pk": "o1"})
    table.put_item(Item={"pk": "o1"})
    table.update_item(Key={"pk": "o1"}, UpdateExpression="SET x = :v")
    table.delete_item(Key={"pk": "o1"})

    factory_table = get_table()
    factory_table.get_item(Key={"pk": "o1"})
    factory_table.put_item(Item={"pk": "o1"})


def untraced_table_negative(cache):
    cache.get_item(key="o1")
    cache.put_item(item={"pk": "o1"})
    cache.get_item(Item={"pk": "o1"})
    cache.put_item(Key={"pk": "o1"})
