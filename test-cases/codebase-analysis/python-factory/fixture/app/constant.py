from app.factory import make_app

app = make_app()
PATH = "/users"


@app.get(PATH)
def users():
    pass


def initialize():
    global nested
    nested = make_app()


def configure():
    initialize()


configure()
alias = nested


@alias.get(PATH)
def nested_users():
    pass
