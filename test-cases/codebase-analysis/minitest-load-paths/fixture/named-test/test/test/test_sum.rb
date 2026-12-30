require "minitest/autorun"

class SumTest < Minitest::Test
  def test_sum
    assert_equal 5, 2 + 3
  end
end
