import XCTest
import hello_world

final class HelloWorldTests: XCTestCase {
    func testAdd() {
        XCTAssertEqual(hello_world.add(left: 2, right: 3), 5)
    }
}
