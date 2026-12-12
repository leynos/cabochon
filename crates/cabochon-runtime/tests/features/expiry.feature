Feature: Withdraw authority while retaining discovery
  Scenario: A preview grant expires
    Given an authorized preview with a ten second grant
    When the preview reaches its expiry instant
    Then the preview remains discoverable
    And dispatch records expiry without invoking the provider
