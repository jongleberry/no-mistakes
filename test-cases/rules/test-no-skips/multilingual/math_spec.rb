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

RSpec.describe 'totals' do
  it 'reads' do
    expect(total).to eq(9)
  end
  it 'reads and verifies' do
    expect(total).to eq(9)
    expect(valid).to be(true)
  end
  context 'separate suite' do
    it 'reads and stores' do
      expect(total).to eq(9)
      store(total)
    end
  end
  it 'keeps deferred work' do
    deferred = proc { skip("unused") }
    postponed = Proc.new { skip("unused") }
    later = lambda { pending("unused") }
    expect(deferred).to be_a(Proc)
  end
end

RSpec.describe 'helpers' do
  let(:unused) { skip('unused') }
  subject { pending('unused') }
  def helper
    skip('unused')
  end
  it('works') { expect(ready).to be(true) }
end

RSpec.describe 'metadata', skip: true do
  it('offline') { check_network }
end

RSpec.describe 'registration' do
  it 'disabled', skip: true do
    check_service
  end
  specify('pending', pending: 'later') { check_state }
  it('enabled', skip: false, pending: nil) { check_success }
  it('nested', options: {skip: true}) { check_nested }
  it('computed', skip: offline) { check_dynamic }
  it('overridden', skip: true, **flags) { check_override }
end

RSpec.describe 'network' do
  it 'checks the right operand' do
    offline && skip('offline')
    online or pending('waiting')
    available || skip
  end
  it 'evaluates the left operand' do
    skip('always') && unreachable
  end
end
