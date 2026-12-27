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
