class OrdersControllerTest < ActionDispatch::IntegrationTest
  test "shows heading" do
    get orders_path
    assert_select "h1", "Orders"
  end
end
