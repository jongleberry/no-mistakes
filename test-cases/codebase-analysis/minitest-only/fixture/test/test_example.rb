require "minitest/autorun"

class TestExample < Minitest::Test
  def test_sum
    assert_equal 4, 2 + 2
  end
end
