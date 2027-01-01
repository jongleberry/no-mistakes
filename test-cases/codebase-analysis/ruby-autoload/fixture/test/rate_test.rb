require "minitest/autorun"
require "parcel/rate"
class RateTest < Minitest::Test
  def test_cost
    assert_operator Parcel::Pricing::Rate.new.cost, :>, 0
  end
end
