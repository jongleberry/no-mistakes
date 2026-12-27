class RegionalInvoice < Invoice
  def tax_rate
    Taxes::Rate
  end
end
