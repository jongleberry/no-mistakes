import lumora as prism

def tint(depth):
    global prism
    if depth:
        tint(depth - 1)
    import velnix as prism

def gleam():
    tint(2)
    return prism.Glint()
