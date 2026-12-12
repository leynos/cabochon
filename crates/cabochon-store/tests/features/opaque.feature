Feature: Preserve opaque project data
  Scenario: A missing provider cannot erase a newer envelope
    Given a project made by a newer chart provider
    When the project is opened and saved without that provider
    Then the unknown fields and original payload survive exactly
