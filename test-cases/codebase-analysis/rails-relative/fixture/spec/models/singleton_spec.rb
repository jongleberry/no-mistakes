module Admin
  class << self
    def price
      self::Billing::Price
    end
  end
end
