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
