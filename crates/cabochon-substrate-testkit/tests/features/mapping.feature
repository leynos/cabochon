Feature: Project one scene onto a display and a page
  Scenario: Zoom the surface without changing physical output
    Given a scene point one inch from the origin
    When the host draws at 125 percent and exports to a page
    Then the display position is 120 pixels
    And the page position is 72 points
