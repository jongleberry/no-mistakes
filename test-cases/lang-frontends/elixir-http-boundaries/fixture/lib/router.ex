defmodule Reports.Router do
  resources "/reports", ReportController # public
  resources "/exports", ExportController #[comment after a resource]
  resources "/private", PrivateController, only: [:index] #[unsupported options]
end
