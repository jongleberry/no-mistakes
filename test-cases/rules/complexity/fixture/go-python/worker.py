class Worker:
    def run(self, values):
        try:
            return [x for x in values if x and x > 1]
        except ValueError:
            return []

def route(x):
    match x:
        case 1:
            return True
        case _:
            return False
