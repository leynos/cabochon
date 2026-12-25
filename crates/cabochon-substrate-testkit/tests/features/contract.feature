Feature: Lapidary scenes describe geometry independently of devices

  Scenario: The topmost hit region wins
    Given a scene with two overlapping hit regions "back" and "front"
    When the point inside both regions is hit-tested
    Then the result is "front"

  Scenario: Clipping hides hit regions
    Given a hit region inside a group clipped to its left half
    When a point in the right half of the region is hit-tested
    Then no hit region is reported

  Scenario: Embedded scenes keep their identity
    Given a scene that embeds another scene containing hit region "price"
    When a point inside "price" is hit-tested
    Then the result path names the embedded scene and then "price"

  Scenario: Editing one shape damages only that shape
    Given a resolved scene with three separated rectangles
    When the middle rectangle is recoloured
    Then the damage equals the middle rectangle's bounds

  Scenario: Scene documents round-trip
    Given a scene with a clipped, rotated group containing text and an image
    When it is encoded as a scene document and decoded
    Then the decoded scene equals the original
