Feature: Inspect a currency projection

  Scenario: Display the converted value
    Given a sterling balance of 1250 minor units in the euro view
    When the host displays and exports the cell
    Then the accessible amount is EUR 15.00
