Feature: Insertion positions within a label
  Scenario: A joined emoji is one editable cell
    Given a label containing a joined emoji followed by a letter
    When the test adapter shapes the label
    Then the first advance clears the entire emoji
