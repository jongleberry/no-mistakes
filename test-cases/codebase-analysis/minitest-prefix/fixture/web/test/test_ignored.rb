require "minitest/autorun"

class TestIgnored < Minitest::Test
  def test_truth
    assert true
  end
end
