class OrdersHelperTest < ActionView::TestCase
  include OrdersHelper
  test "heading" do
    assert_equal "Orders", heading
  end
end
