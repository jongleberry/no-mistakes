from redis import Redis


def connect(url):
    return Redis.from_url(url)
