require_relative '../support/cart_factory'

RSpec.describe CartFactory do
  it 'makes an empty cart' do
    expect(CartFactory.make).to eq([])
  end
end
