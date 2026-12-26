from tests.generated import case

for name in ("one", "two"):
    globals()[f"test_{name}"] = case()
