require "minitest/autorun"
require "parcel/pricing/rate"

class RateTest < Minitest::Test
  def test_positive
    assert_operator Parcel::Pricing::Rate.amount, :>, 0
  end
end
