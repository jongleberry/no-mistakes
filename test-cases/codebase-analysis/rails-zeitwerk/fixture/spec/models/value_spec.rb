RSpec.describe "default amount" do
  it("defaults to one") { expect(Price::DEFAULT).to eq(1) }
end
