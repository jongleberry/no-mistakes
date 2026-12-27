RSpec.describe 'connection' do
  before { skip 'offline' }
  it('connects') { expect(connected).to be(true) }
end

RSpec.describe 'service' do
  before { expect(ready).to be(true) }
  it('is ready') { expect(ready).to be(true) }
end
