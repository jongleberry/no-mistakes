require "minitest/autorun"
require "parcel"
class QuoteTest < Minitest::Test
  def test_quote
    assert_equal 1, Parcel.quote
  end
end
