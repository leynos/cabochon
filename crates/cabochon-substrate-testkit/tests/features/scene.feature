Feature: Compose independently authored scenes
  Scenario: Place the same page twice
    Given a page with two placements of the same child
    When the page is exchanged as a scene document
    And the page is validated
    Then both placements may reuse the child root identifier
    And duplicate placement identifiers are rejected
