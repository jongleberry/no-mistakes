RSpec.xdescribe "offline" do
  xcontext "later" do
    xexample("first") { expect(active).to be(true) }
    xspecify("second") { expect(active).to be(true) }
  end
end
RSpec.describe "examples", :pending do
  it("offline", :skip) { check_service }
  example("later", :pending) { check_service }
  example("active", skip: false) { check_ready }
  example("active", :skip, skip: false) { check_enabled }
end
context "service", :skip do
  specify("working") { verify }
end

RSpec.describe "active" do
  it("enabled", :pending, pending: false) { verify_enabled }
  example("live", :fast) { check_live }
end
