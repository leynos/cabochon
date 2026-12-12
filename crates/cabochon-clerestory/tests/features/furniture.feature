Feature: Resource-driven window furniture

  Scenario: The same controls work with keyboard, pointer and an input method
    Given a window with the bundled fonts
    Then the canvas and menus have named controls
    When About opens by shortcut and then by menu
    Then both routes dispatch alike and restore focus
    When the greeting field composes and commits Chinese text
    Then only the committed greeting reaches the document
