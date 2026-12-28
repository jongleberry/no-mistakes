def test_control(uid, cache):
    cache.get("key_{}".format(uid))
    cache.get("name_%s" % uid)
    cache.get("label_" + uid)
