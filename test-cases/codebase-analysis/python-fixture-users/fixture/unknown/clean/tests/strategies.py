from hypothesis import strategies as st


@st.composite
def orders(draw):
    return {"total": draw(st.integers(min_value=0))}
