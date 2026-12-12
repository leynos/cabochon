Feature: Formula authority belongs to the session
  Scenario: Transfer a live value to another project directory
    Given a formula calculated from an approved note
    When the project is reopened from an exported copy
    Then the result stays private until the source is approved again
