Feature: Recover the committed generation after a runtime crash
  Scenario: One provider has installed its committed head
    Given a commit with only the first head installed
    When the coordinator restarts while the second provider is offline
    Then both new values remain visible
    And repeated cleanup installs the remaining head exactly once
