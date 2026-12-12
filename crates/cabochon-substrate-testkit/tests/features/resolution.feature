Feature: Pointer delivery follows painting order
  Scenario: Overlapping regions share a point
    Given two overlapping hit regions
    When the front region is clipped to its left half
    Then the front region wins on the left
    And the back region wins at the exclusive clip edge
