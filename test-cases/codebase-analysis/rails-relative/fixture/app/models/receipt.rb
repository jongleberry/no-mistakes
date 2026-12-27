class Receipt
  include Zeta
  include Billing

  def tax_rate
    Taxes::Rate
  end
end
