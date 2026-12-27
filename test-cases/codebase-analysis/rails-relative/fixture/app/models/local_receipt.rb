class LocalReceipt
  prepend Billing
  include Zeta

  RATE = self::Taxes::Rate
end
