from flask import Flask


def create_app():
    app = Flask(__name__)
    app.config.update(TESTING=True)
    return app


app = create_app()


@app.get("/products")
def setup_products():
    return []
