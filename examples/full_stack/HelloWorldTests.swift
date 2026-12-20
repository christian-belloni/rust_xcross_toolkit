import XCTest
import hello

final class HelloTests: XCTestCase {
    func testAdd() {
        XCTAssertEqual(hello.add(left: 2, right: 3), 5)
    }
}
