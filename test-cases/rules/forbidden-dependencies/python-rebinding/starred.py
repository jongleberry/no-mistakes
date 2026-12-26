import orders as provider

items = range(2)
results = []
for _ in [*items]:
    results.append(provider.Status())
    import users as provider
