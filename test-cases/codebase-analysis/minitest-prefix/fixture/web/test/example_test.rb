require "minitest/autorun"
require_relative "test_ignored"

class ExampleTest < Minitest::Test
  def test_truth
    assert true
  end
end
