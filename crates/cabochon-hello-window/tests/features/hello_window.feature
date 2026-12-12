Feature: The hello window comes from application resources

  Scenario: Embedded resources work outside the source directory
    Given an empty working directory
    When the headless application presents its first frame
    Then the window and menus have the bundled names

  Scenario: A changed title takes effect on the next launch
    Given a resource directory with a translated title
    When the same executable opens that directory
    Then the presented title is Bonjour

  Scenario: Menu export publishes every output
    Given an empty working directory
    When the user chooses Export in the File menu
    Then the directory holds the document bundle
