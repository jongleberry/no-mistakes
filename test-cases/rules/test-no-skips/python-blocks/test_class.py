import pytest
from typing import TYPE_CHECKING

class Test_if:
    if enabled:
        @pytest.mark.skip
        def test_skip_if(self): assert skipped_class_if()
        def test_plain_if(self): assert plain_class_if()
        def test_copy_if(self): assert plain_class_if()
        def helper_if(self): pytest.skip("helper")
        class TestNested_if:
            def test_inner(self): pytest.skip("class_if")

class Test_elif:
    if other:
        pass
    elif enabled:
        @pytest.mark.skip
        def test_skip_elif(self): assert skipped_class_elif()
        def test_plain_elif(self): assert plain_class_elif()
        def test_copy_elif(self): assert plain_class_elif()
        def helper_elif(self): pytest.skip("helper")
        class TestNested_elif:
            def test_inner(self): pytest.skip("class_elif")

class Test_else:
    if other:
        pass
    else:
        @pytest.mark.skip
        def test_skip_else(self): assert skipped_class_else()
        def test_plain_else(self): assert plain_class_else()
        def test_copy_else(self): assert plain_class_else()
        def helper_else(self): pytest.skip("helper")
        class TestNested_else:
            def test_inner(self): pytest.skip("class_else")

class Test_try:
    try:
        @pytest.mark.skip
        def test_skip_try(self): assert skipped_class_try()
        def test_plain_try(self): assert plain_class_try()
        def test_copy_try(self): assert plain_class_try()
        def helper_try(self): pytest.skip("helper")
        class TestNested_try:
            def test_inner(self): pytest.skip("class_try")
    except ImportError:
        pass

class Test_except:
    try:
        load()
    except ImportError:
        @pytest.mark.skip
        def test_skip_except(self): assert skipped_class_except()
        def test_plain_except(self): assert plain_class_except()
        def test_copy_except(self): assert plain_class_except()
        def helper_except(self): pytest.skip("helper")
        class TestNested_except:
            def test_inner(self): pytest.skip("class_except")

class Test_finally:
    try:
        load()
    finally:
        @pytest.mark.skip
        def test_skip_finally(self): assert skipped_class_finally()
        def test_plain_finally(self): assert plain_class_finally()
        def test_copy_finally(self): assert plain_class_finally()
        def helper_finally(self): pytest.skip("helper")
        class TestNested_finally:
            def test_inner(self): pytest.skip("class_finally")

class Test_with:
    with context():
        @pytest.mark.skip
        def test_skip_with(self): assert skipped_class_with()
        def test_plain_with(self): assert plain_class_with()
        def test_copy_with(self): assert plain_class_with()
        def helper_with(self): pytest.skip("helper")
        class TestNested_with:
            def test_inner(self): pytest.skip("class_with")

class Test_typing:
    if TYPE_CHECKING:
        @pytest.mark.skip
        def test_skip_typing(self): assert skipped_class_typing()
        def test_plain_typing(self): assert plain_class_typing()
        def test_copy_typing(self): assert plain_class_typing()
        def helper_typing(self): pytest.skip("helper")
        class TestNested_typing:
            def test_inner(self): pytest.skip("class_typing")

class Test_main:
    if __name__ == "__main__":
        @pytest.mark.skip
        def test_skip_main(self): assert skipped_class_main()
        def test_plain_main(self): assert plain_class_main()
        def test_copy_main(self): assert plain_class_main()
        def helper_main(self): pytest.skip("helper")
        class TestNested_main:
            def test_inner(self): pytest.skip("class_main")

class Test_try_else:
    try:
        load()
    except ImportError:
        pass
    else:
        @pytest.mark.skip
        def test_skip_try_else(self): assert skipped_class_try_else()
        def test_plain_try_else(self): assert plain_class_try_else()
        def test_copy_try_else(self): assert plain_class_try_else()
        def helper_try_else(self): pytest.skip("helper")
        class TestNested_try_else:
            def test_inner(self): pytest.skip("class_try_else")
