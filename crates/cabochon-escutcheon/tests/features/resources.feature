Feature: Check resource references before showing a window
  Scenario: A dangling command points to its use
    Given a File menu that refers to an undeclared command
    When the manifest is compiled
    Then the checker identifies the command at line 3 column 10
