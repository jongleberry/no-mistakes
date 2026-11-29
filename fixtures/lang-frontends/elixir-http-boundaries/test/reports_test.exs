defmodule Reports.ClientTest do
  get "/test-only", ReportController, :index

  test "reports are available" do
    Req.get("/reports")
  end
end
