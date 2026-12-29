require "minitest/autorun"
require "labeler"

class ParcelTest < Minitest::Test
  def test_label
    assert_equal "Box", Labeler.name_for(:box)
  end
end
