from coins import Status
try:
    from notes import Status
    check_balance()
    from coins import Status
except ValueError:
    pass
