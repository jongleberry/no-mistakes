class Report; include Billing if ENV["EARLY"]; include Other; include Billing; def self.read; Rate; end; end
