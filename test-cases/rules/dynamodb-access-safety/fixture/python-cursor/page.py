import boto3
db = boto3.client("dynamodb")
page = db.scan(TableName="Archive")
while "LastEvaluatedKey" in page:
    page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def export():
    page = db.scan(TableName="Archive")
    total = 0
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            total += page["Count"]
        except RuntimeError:
            raise
    return total


def limited():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", Limit=10, ExclusiveStartKey=page["LastEvaluatedKey"])


def once():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        break


def different_key():
    page = db.scan(TableName="Archive")
    while "Items" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def counted():
    page = db.scan(TableName="Archive")
    remaining = 3
    while "LastEvaluatedKey" in page and remaining:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        remaining -= 1


def manual_stop():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        if page["Count"] == 0:
            break
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def extend_before(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        items.extend(page["Items"])
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def extend_after(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        items.extend(page["Items"])


def iterate_before(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        for item in page["Items"]:
            items.append(item)
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def iterate_after(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            items.append(item)


def extend_before_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            items.extend(page["Items"])
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def extend_after_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            items.extend(page["Items"])
        except RuntimeError:
            raise


def iterate_before_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            for item in page["Items"]:
                items.append(item)
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def iterate_after_in_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            for item in page["Items"]:
                items.append(item)
        except RuntimeError:
            raise


def early_return(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            return items


def abort(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            raise RuntimeError()


def replace(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page = {}


def clear(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page.clear()


def remove_key(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            del page["LastEvaluatedKey"]


def overwrite_key(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            page["LastEvaluatedKey"] = None


def skip(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            continue


def bind_item(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        if len(items) >= 10:
            for page in page["Items"]:
                items.append(page)


# Report: these exits only affect item processing.
def item_continue(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            if not item:
                continue
            items.append(item)


def item_break(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        for item in page["Items"]:
            if not item:
                break
            items.append(item)
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def inner_while(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            pending = list(page["Items"])
            while pending:
                item = pending.pop()
                if not item:
                    continue
                items.append(item)
                break
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def item_handler(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            for item in page["Items"]:
                try:
                    items.append(item["id"])
                except KeyError:
                    continue
        except RuntimeError:
            raise


def deep_else(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        for item in page["Items"]:
            for field in item:
                if field:
                    break
            else:
                continue
            items.append(item)
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def page_else(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
    else:
        return items


# Quiet: page exits, changes to the response, or uncertain control flow.
def for_else():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            if item:
                break
        else:
            break


def while_else(pending):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        while pending:
            pending.pop()
        else:
            continue
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def nested_return():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            if item:
                return item


def nested_raise():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            if item:
                raise RuntimeError()


def with_exit(lock):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        with lock:
            if page["Count"]:
                break


def match_exit():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        match page["Count"]:
            case 0:
                break


def handler_break():
    budget = iter(range(3))
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            next(budget)
        except StopIteration:
            break


def handler_return(budget):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            next(budget)
        except RuntimeError:
            raise
        except StopIteration:
            return page


def handler_write(budget):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            next(budget)
        except StopIteration:
            page.clear()


def handler_binding():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError as page:
            continue


def handler_raise(budget):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            next(budget)
        except StopIteration:
            raise RuntimeError()


def item_handler_return():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        for item in page["Items"]:
            try:
                print(item["id"])
            except KeyError:
                return


def try_else():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise
        else:
            break


def try_finally():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        finally:
            break


def asserted_budget():
    remaining = 3
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        assert remaining
        remaining -= 1
        page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])


def handler_continue(budget):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            next(budget)
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except StopIteration:
            continue


def handler_rebind():
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError as page:
            print(page)


# Report: processing outside the request wrapper still visits every page.
def process_before_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        items.extend(page["Items"])
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise


def process_after_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise
        items.extend(page["Items"])


def iterate_after_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise
        for item in page["Items"]:
            items.append(item)


def request_with(items, lock):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        with lock:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        items.extend(page["Items"])


# Quiet: these limits still apply when processing sits outside the wrapper.
def budget_before_try(items):
    budget = iter(range(1))
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        items.extend(page["Items"])
        try:
            next(budget)
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except StopIteration:
            break


def stop_after_try(items):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        try:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
        except RuntimeError:
            raise
        items.extend(page["Items"])
        if len(items) >= 2:
            return


def stop_inside_with(items, lock):
    page = db.scan(TableName="Archive")
    while "LastEvaluatedKey" in page:
        with lock:
            page = db.scan(TableName="Archive", ExclusiveStartKey=page["LastEvaluatedKey"])
            if page["Count"]:
                break
        items.extend(page["Items"])
