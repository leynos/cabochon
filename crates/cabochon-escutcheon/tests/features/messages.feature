Feature: Display application resources
  Scenario: A missing label falls back to English
    Given an incomplete French translation
    When the application opens in French
    Then the File menu shows Fichier with Ctrl+Q for Quit
    And the About title falls back to English
