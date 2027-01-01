class ReportTest < ActiveSupport::TestCase
  def test_report
    assert Api::V2API.new
    assert Report2025.new
  end
end
