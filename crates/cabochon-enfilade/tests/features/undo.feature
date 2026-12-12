Feature: Restore the value without reviving obsolete edits
  Scenario: Undo an edit to a shared amount
    Given an amount with an outstanding draft
    When a second editor commits a change and then undoes it
    Then the original bytes are visible under a new revision
    And the outstanding draft conflicts without changing the amount
