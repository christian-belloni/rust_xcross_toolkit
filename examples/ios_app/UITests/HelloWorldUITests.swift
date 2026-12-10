import XCTest

final class HelloWorldUITests: XCTestCase {
    func testLibraryResultIsShown() {
        let app = XCUIApplication()
        app.launch()

        let result = app.staticTexts["result"]
        XCTAssertTrue(result.waitForExistence(timeout: 15))
        XCTAssertEqual(result.label, "2 + 3 = 5")
    }
}
