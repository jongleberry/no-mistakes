require_relative "../../app/models/price"
RSpec.describe "direct" do
  it("a") { expect(Price.of(1)).to eq(1) }
end
