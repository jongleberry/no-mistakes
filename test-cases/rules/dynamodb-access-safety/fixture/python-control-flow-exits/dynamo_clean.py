import boto3


def loop_and_try_clean(cond, items, other):
    # Literal loop: continue after rebind to unrelated
    c_lit_post = boto3.client("dynamodb")
    for _ in [1, 2]:
        c_lit_post = other()
        if cond:
            continue
    c_lit_post.scan()

    # Literal loop: continue in nested loop belongs to inner loop only
    c_lit_nested = boto3.client("dynamodb")
    for _ in [1, 2]:
        for _ in items:
            if cond:
                continue
        c_lit_nested = other()
    c_lit_nested.scan()

    # Literal loop: continue before rebind with else rebind (no break)
    c_lit_else = boto3.client("dynamodb")
    for _ in [1, 2]:
        if cond:
            continue
        c_lit_else = other()
    else:
        c_lit_else = other()
    c_lit_else.scan()

    # Dynamic loop: continue after rebind with else rebind (no break)
    c_dyn_else = boto3.client("dynamodb")
    for _ in items:
        c_dyn_else = other()
        if cond:
            continue
    else:
        c_dyn_else = other()
    c_dyn_else.scan()

    # Dynamic loop: nested continue before outer rebind with else rebind
    c_dyn_nested = boto3.client("dynamodb")
    for _ in items:
        for _ in [1, 2]:
            if cond:
                continue
        c_dyn_nested = other()
    else:
        c_dyn_nested = other()
    c_dyn_nested.scan()

    # While loop: continue after rebind with else rebind (no break)
    c_w_else = boto3.client("dynamodb")
    while cond():
        c_w_else = other()
        if items:
            continue
    else:
        c_w_else = other()
    c_w_else.scan()

    # While loop: nested continue before outer rebind with else rebind
    c_w_nested = boto3.client("dynamodb")
    while cond():
        for _ in [1, 2]:
            if items:
                continue
        c_w_nested = other()
    else:
        c_w_nested = other()
    c_w_nested.scan()

    # Nested function inside loop/try does not leak break/continue/try state
    c_fn_iso = boto3.client("dynamodb")
    for _ in [1, 2]:
        def inner():
            for _ in items:
                continue
            return other()
        c_fn_iso = inner()
    c_fn_iso.scan()

    # try clean twin: except rebinds before scan
    try:
        c_try_clean = boto3.client("dynamodb")
        raise RuntimeError("boom")
    except RuntimeError:
        c_try_clean = other()
        c_try_clean.scan()

    # try clean twin: only binds unrelated
    try:
        c_try_unrel = other()
        raise RuntimeError("boom")
    except RuntimeError:
        c_try_unrel.scan()
