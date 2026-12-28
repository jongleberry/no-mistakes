import pytest
from typing import TYPE_CHECKING

if enabled:
    @pytest.mark.skip
    def test_skip_if(): assert skipped_module_if()
    def test_plain_if(): assert plain_module_if()
    def test_copy_if(): assert plain_module_if()
    def helper_if(): pytest.skip("helper")
    class TestNested_if:
        def test_inner(self): pytest.skip("module_if")

if other:
    pass
elif enabled:
    @pytest.mark.skip
    def test_skip_elif(): assert skipped_module_elif()
    def test_plain_elif(): assert plain_module_elif()
    def test_copy_elif(): assert plain_module_elif()
    def helper_elif(): pytest.skip("helper")
    class TestNested_elif:
        def test_inner(self): pytest.skip("module_elif")

if other:
    pass
else:
    @pytest.mark.skip
    def test_skip_else(): assert skipped_module_else()
    def test_plain_else(): assert plain_module_else()
    def test_copy_else(): assert plain_module_else()
    def helper_else(): pytest.skip("helper")
    class TestNested_else:
        def test_inner(self): pytest.skip("module_else")

try:
    @pytest.mark.skip
    def test_skip_try(): assert skipped_module_try()
    def test_plain_try(): assert plain_module_try()
    def test_copy_try(): assert plain_module_try()
    def helper_try(): pytest.skip("helper")
    class TestNested_try:
        def test_inner(self): pytest.skip("module_try")
except ImportError:
    pass

try:
    load()
except ImportError:
    @pytest.mark.skip
    def test_skip_except(): assert skipped_module_except()
    def test_plain_except(): assert plain_module_except()
    def test_copy_except(): assert plain_module_except()
    def helper_except(): pytest.skip("helper")
    class TestNested_except:
        def test_inner(self): pytest.skip("module_except")

try:
    load()
finally:
    @pytest.mark.skip
    def test_skip_finally(): assert skipped_module_finally()
    def test_plain_finally(): assert plain_module_finally()
    def test_copy_finally(): assert plain_module_finally()
    def helper_finally(): pytest.skip("helper")
    class TestNested_finally:
        def test_inner(self): pytest.skip("module_finally")

with context():
    @pytest.mark.skip
    def test_skip_with(): assert skipped_module_with()
    def test_plain_with(): assert plain_module_with()
    def test_copy_with(): assert plain_module_with()
    def helper_with(): pytest.skip("helper")
    class TestNested_with:
        def test_inner(self): pytest.skip("module_with")

if TYPE_CHECKING:
    @pytest.mark.skip
    def test_skip_typing(): assert skipped_module_typing()
    def test_plain_typing(): assert plain_module_typing()
    def test_copy_typing(): assert plain_module_typing()
    def helper_typing(): pytest.skip("helper")
    class TestNested_typing:
        def test_inner(self): pytest.skip("module_typing")

if __name__ == "__main__":
    @pytest.mark.skip
    def test_skip_main(): assert skipped_module_main()
    def test_plain_main(): assert plain_module_main()
    def test_copy_main(): assert plain_module_main()
    def helper_main(): pytest.skip("helper")
    class TestNested_main:
        def test_inner(self): pytest.skip("module_main")

try:
    load()
except ImportError:
    pass
else:
    @pytest.mark.skip
    def test_skip_try_else(): assert skipped_module_try_else()
    def test_plain_try_else(): assert plain_module_try_else()
    def test_copy_try_else(): assert plain_module_try_else()
    def helper_try_else(): pytest.skip("helper")
    class TestNested_try_else:
        def test_inner(self): pytest.skip("module_try_else")
