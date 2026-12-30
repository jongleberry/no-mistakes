module Parcel
  autoload :Pricing, "parcel/pricing"
  def self.quote
    Pricing::Rate.new.cost
  end
end

# A literal example in documentation must not add a load.
EXAMPLE = 'autoload :Rate, "parcel/other"'
