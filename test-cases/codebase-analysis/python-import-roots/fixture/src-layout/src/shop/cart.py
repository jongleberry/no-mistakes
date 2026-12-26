import logging

import redis

from shop.pricing import total

logger = logging.getLogger(__name__)
sessions = redis.Redis()


def checkout(items):
    logger.info("checkout")
    return total(items)
