import pytest

import studio.tones.palette


@pytest.fixture
def pigment():
    return studio.tones.palette.shade()
