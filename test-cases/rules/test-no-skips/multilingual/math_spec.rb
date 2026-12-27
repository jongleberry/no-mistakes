RSpec.describe 'math' do
  xit 'first' do
    expect(score).to eq(42)
  end
  it 'second' do
    expect(score).to eq(42)
  end
  it 'later' do
    pending 'later'
  end
  it "missing" do
    skip
  end
end

RSpec.describe 'operating system' do
  before do
    skip('offline') if offline
  end
  it('available') { expect(online).to be(true) }
end
