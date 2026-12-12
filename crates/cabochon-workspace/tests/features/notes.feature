Feature: Independent notes
  Scenario: Move a linked note before transferring the project
    Given two notes with reciprocal links
    When the destination moves to a new folder and title
    Then the imported note graph still contains both links
