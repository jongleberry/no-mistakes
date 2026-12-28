import os
from helpers import labels
from .helpers import translations

def test_lookup_keys(name, d, key, lang, response):
    os.environ.get(f"{name}_URL")
    d.get(f"{key}_id")
    labels.get(f"{lang}_title")
    translations.get(f"labels/{lang}")
    data = response.json()
    data.get(f"{lang}_name")
    response.json().get(f"cache/{key}")
    with open_mapping() as mapping:
        mapping.get(f"{lang}_name")
