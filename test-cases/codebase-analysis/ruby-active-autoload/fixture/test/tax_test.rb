require "minitest/autorun"
require "parcel/pricing/tax"

class TaxTest < Minitest::Test
  def test_positive
    assert_operator Parcel::Pricing::Tax.amount, :>, 0
  end
end
