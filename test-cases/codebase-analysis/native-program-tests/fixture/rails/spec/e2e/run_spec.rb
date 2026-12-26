require "open3"

RSpec.describe "the greet script" do
  it "prints the greeting" do
    output, = Open3.capture2("ruby", "script/greet.rb")
    expect(output).to eq("hello\n")
  end
end
