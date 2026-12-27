RSpec.describe "Examples" do
  it("a") { skip }
  it "b" do
    skip if unavailable
  end
  it "c" do
    if unavailable
      skip
    end
  end
  it "d" do
    skip = 42
    skip
  end
end

RSpec.describe 'captured' do
  skip = 42
  it('enabled') { skip }
  context 'nested' do
    pending = true
    it 'reads both locals' do
      skip
      pending
    end
    it('explicit call') { skip("offline") }
  end
  it('parameter') { |pending| pending }
end
