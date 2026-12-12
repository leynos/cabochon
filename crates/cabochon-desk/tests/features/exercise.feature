Feature: A live placement
  Scenario: Restart the host and change authoring route
    Given a document displaying a compact currency object
    When the Rust provider saves a new balance
    Then the compact provider reopens the same placement with the new balance
