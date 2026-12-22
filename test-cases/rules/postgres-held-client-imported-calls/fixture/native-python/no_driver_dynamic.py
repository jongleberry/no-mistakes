import courier


def dynamic_receiver_without_driver():
    c1 = get_pool().getconn()
    courier.send()
    with get_pool().connection():
        courier.send()
    return c1


async def dynamic_async_without_driver():
    c2 = await get_pool().acquire()
    courier.send()
    return c2
