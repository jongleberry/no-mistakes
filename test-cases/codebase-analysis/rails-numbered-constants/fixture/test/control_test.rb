class ControlTest < ActiveSupport::TestCase
  def test_control
    assert Api::V2api.new
  end
end
