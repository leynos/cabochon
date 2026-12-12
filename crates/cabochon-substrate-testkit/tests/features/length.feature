Feature: Exchange physical coordinates
  Scenario: Preserve a point across document interchange
    Given a point in a source document
    When the coordinate is exported and read again
    Then the destination places it at 12700 EMU
