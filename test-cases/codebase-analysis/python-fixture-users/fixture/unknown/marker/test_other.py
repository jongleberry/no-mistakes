from marker.marks import needs_session


@needs_session
def test_other():
    assert True
