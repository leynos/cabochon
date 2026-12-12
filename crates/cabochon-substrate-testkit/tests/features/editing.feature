Feature: Damage follows embedded content

  Scenario: Move an embed beyond the viewport
    Given a rotated embedded label with an image and clipped marker
    When the label crosses both page edges and returns with different text
    Then every frame matches fresh pixels and only snapped damage is written
