# Price.of(1)
RSpec.describe "list Price" do
  it("prints a symbol") { expect(:Price.to_s).to eq("Price") }
end

module Labels
  Price = "label"
  def self.Price
    "label"
  end
end
Labels.Price
