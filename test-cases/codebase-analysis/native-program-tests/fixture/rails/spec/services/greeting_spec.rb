require_relative "../../app/services/greeting"

RSpec.describe Greeting do
  it { expect(Greeting.text).to eq("hello") }
end
