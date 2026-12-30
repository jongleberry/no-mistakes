require "minitest/autorun"
require "parcel/pricing/discount"

class DiscountTest < Minitest::Test
  def test_discount
    assert_instance_of Discount, Discount.new
  end
end
