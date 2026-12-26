import orders as provider

def current():
    return provider.Status()

initial = current()
current = None
import users as provider
