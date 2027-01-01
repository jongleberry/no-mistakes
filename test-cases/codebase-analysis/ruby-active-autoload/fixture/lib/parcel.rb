require "active_support/dependencies/autoload"

module Parcel
  def self.total
    Pricing.total
  end

  module Pricing
    extend ActiveSupport::Autoload
    autoload :Rate
    autoload :V2API
    autoload_under "legacy" do
      autoload :Discount
    end
    autoload ENV.fetch("EXTRA_FEATURE", "Fee").to_sym

    eager_autoload do
      autoload :Tax
    end

    def self.total
      Rate.amount + Tax.amount
    end
  end
end

module Plain
  def self.autoload(name)
    name
  end
  autoload :Discount
end
