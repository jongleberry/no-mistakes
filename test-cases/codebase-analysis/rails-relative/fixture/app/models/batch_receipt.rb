class BatchReceipt
  include Billing, Zeta

  def rate
    Taxes::Rate
  end
end
