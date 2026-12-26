import orders as harbor
try:
    raise RuntimeError
except RuntimeError:
    pass
else:
    harbor.Status()
