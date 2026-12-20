import SwiftUI
import hello

@main
struct HelloApp: App {
    var body: some Scene {
        WindowGroup {
            Text("2 + 3 = \(add(left: 2, right: 3))")
                .accessibilityIdentifier("result")
        }
    }
}
