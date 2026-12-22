import boto3


def loop_and_try_reported(cond, items, other):
    # Literal loop: continue before rebind
    c_lit_pre = boto3.client("dynamodb")
    for _ in [1, 2]:
        if cond:
            continue
        c_lit_pre = other()
    c_lit_pre.scan()

    # Literal loop: continue after bind & before rebind
    for _ in [1, 2]:
        c_lit_mid = boto3.client("dynamodb")
        if cond:
            continue
        c_lit_mid = other()
    c_lit_mid.scan()

    # Literal loop: break after bind & before rebind (skips else)
    for _ in [1, 2]:
        c_lit_brk = boto3.client("dynamodb")
        if cond:
            break
        c_lit_brk = other()
    else:
        c_lit_brk = other()
    c_lit_brk.scan()

    # Dynamic loop: continue before rebind
    c_dyn_pre = boto3.client("dynamodb")
    for _ in items:
        if cond:
            continue
        c_dyn_pre = other()
    c_dyn_pre.scan()

    # Dynamic loop: continue after bind & before rebind
    for _ in items:
        c_dyn_mid = boto3.client("dynamodb")
        if cond:
            continue
        c_dyn_mid = other()
    c_dyn_mid.scan()

    # Dynamic loop: continue after rebind (0 iterations still possible without else)
    c_dyn_zero = boto3.client("dynamodb")
    for _ in items:
        c_dyn_zero = other()
        if cond:
            continue
    c_dyn_zero.scan()

    # Dynamic loop: break after bind & before rebind
    for _ in items:
        c_dyn_brk = boto3.client("dynamodb")
        if cond:
            break
        c_dyn_brk = other()
    c_dyn_brk.scan()

    # While loop: continue before rebind
    c_w_pre = boto3.client("dynamodb")
    while cond():
        if items:
            continue
        c_w_pre = other()
    c_w_pre.scan()

    # While loop: continue after bind & before rebind
    while cond():
        c_w_mid = boto3.client("dynamodb")
        if items:
            continue
        c_w_mid = other()
    c_w_mid.scan()

    # While loop: break after bind & before rebind
    while cond():
        c_w_brk = boto3.client("dynamodb")
        if items:
            break
        c_w_brk = other()
    c_w_brk.scan()

    # try: binds client, raises, then rebinds -> visible in except and after
    try:
        c_try = boto3.client("dynamodb")
        raise RuntimeError("boom")
        c_try = other()
    except RuntimeError:
        c_try.scan()

    try:
        c_try_after = boto3.client("dynamodb")
        if cond:
            raise RuntimeError("boom")
        c_try_after = other()
    except RuntimeError:
        pass
    c_try_after.scan()

    # Nested if inside try binds client, raises, then rebinds
    try:
        if cond:
            c_try_if = boto3.client("dynamodb")
            raise RuntimeError("boom")
            c_try_if = other()
    except RuntimeError:
        c_try_if.scan()
