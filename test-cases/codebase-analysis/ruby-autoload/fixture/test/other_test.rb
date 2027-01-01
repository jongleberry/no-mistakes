require "minitest/autorun"
require "parcel/other"
class OtherTest < Minitest::Test
  def test_other
    assert_instance_of Other, Other.new
  end
end
