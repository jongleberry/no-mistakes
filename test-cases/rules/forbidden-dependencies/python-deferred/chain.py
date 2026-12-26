import lumora as prism

def tint():
    global prism
    import velnix as prism

def shade():
    tint()

def gleam():
    shade()
    return prism.Glint()
