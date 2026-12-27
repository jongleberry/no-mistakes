class SharedReceipt
  include Billing
  include Sender

  def tax_rate
    Taxes::Rate
  end
end
