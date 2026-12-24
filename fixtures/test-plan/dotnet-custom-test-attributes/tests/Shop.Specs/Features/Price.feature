Feature: Price
  Scenario: Adds tax
    Given a net price of 10
    Then the price with tax is 12
