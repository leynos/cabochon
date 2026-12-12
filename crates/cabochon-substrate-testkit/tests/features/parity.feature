Feature: Every device receives the same page

  Scenario: One scene, every output
    Given a clipped rotated label with mixed reading directions, an image and a hit region
    When the host renders the page to every workstation
    Then the page, clip and picking geometry agree
    And the portable and print documents preserve the shaped text
