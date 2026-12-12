Feature: External provider conformance
  Scenario: One edit survives recovery
    Given an editable byte with an opaque extension
    When the external provider suite runs
    Then only the committed edit survives
