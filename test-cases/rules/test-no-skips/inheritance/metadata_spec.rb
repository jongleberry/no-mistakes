RSpec.describe "flags" do
  it "symbol", skip: :offline do
    check_symbol
  end
  example("zero", pending: 0) { check_zero }
  specify("number", skip: -2) { check_integer }
  it("float", pending: 2.5) { check_float }
  it("empty array", skip: []) { check_array }
  it("hash", pending: {}) { check_hash }
  it("pattern", skip: /offline/) { check_pattern }
  it("range", pending: 1..2) { check_range }
  it("quoted symbol", skip: :"not ready") { check_quoted }
  it("rocket", { :skip => :offline }) { check_rocket }
  it("computed", skip: ENV["OFFLINE"]) { check_env }
  it("call", pending: waiting?) { check_wait }
  it("variable", skip: offline) { check_flag }
  it("splat first", **opts, skip: 1) { check_order }
  it("splat last", skip: true, **opts) { check_merge }
  it("splat only", **opts) { check_opts }
  it("static splat", **{pending: :later}) { check_static }
  it("computed key", { key => false, skip: true }) { check_key }
  it("unknown key", { skip: true, key => false }) { check_unknown }
  it("cleared", skip: true, **{skip: false}) { check_clear }
  it("explicit", **opts, skip: false, pending: nil) { check_explicit }
  it("enabled", skip: nil, pending: false) { check_enabled }
  it("other key", { "skip" => true }) { check_string }
  it("only title")
  example "planned"
  specify "pending work", :slow
  it("forwarded", &implementation)
  example("also forwarded", :fast, &implementation)
  specify("implemented") { check_implementation }
  context "group", pending: :later do
    it("runs") { check_group }
  end
  context "dynamic", skip: disabled? do
    it("runs") { check_dynamic }
  end
end

RSpec.describe "hooks" do
  after { skip("cleanup") }
  around { |ex| pending("later") if unavailable }
  let!(:client) { skip("client") }
  subject! { skip("subject") }
  it("live") { check_live }
end
