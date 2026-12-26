def test_other(request):
    assert request.getfixturevalue("lookup_session")
