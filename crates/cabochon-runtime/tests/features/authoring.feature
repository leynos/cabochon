Feature: One currency object across bindings
  Scenario: A declaration edits a direct Rust object
    Given a Rust currency placement
    When the selector declaration changes the sterling amount
    Then the Objective Rust presentation reflects the edit
