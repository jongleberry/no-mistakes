# encoding: iso-8859-1
require_relative "../app/models/money"
require_relative "../app/models/price"

class Latin1Test < Minitest::Test
  def test_till
    refute_equal Money, Price, "café"
  end
end
