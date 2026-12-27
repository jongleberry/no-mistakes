class Receipt
  include Billing

  def tax_rate
    Taxes::Rate
  end
end
