load "lib/basket.rb"
RSpec.describe Basket do
 it("has size") { expect(described_class::SIZE).to eq(3) }
end
