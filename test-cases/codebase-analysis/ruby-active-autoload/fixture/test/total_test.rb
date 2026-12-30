require "minitest/autorun"
require "parcel"

class TotalTest < Minitest::Test
  def test_total
    assert_equal 3, Parcel.total
  end
end
