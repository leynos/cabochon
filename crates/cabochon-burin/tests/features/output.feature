Feature: Projecting a retained scene
  Scenario: A broken image has a recoverable preview
    Given a scene whose PNG image bytes are corrupt
    When the host requests a raster preview
    Then the diagnostic identifies the placement and the source remains intact
