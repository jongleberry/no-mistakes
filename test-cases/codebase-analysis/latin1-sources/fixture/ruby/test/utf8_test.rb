require_relative "../app/models/money"
require_relative "../app/models/price"

class Utf8Test < Minitest::Test
  def test_till
    refute_equal Money, Price, "café"
  end
end
