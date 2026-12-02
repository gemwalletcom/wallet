@testable import AppService
import Testing

struct JailbreakChecksTests {
    @Test(arguments: ["/var/jb", "/Applications/Sileo.app", "/Applications/Zebra.app", "/Applications/Cydia.app"])
    func jailbreakPaths(path: String) {
        #expect(JailbreakChecks.hasSuspiciousPaths { $0 == path })
    }

    @Test
    func stockPaths() {
        let paths: Set = ["/Applications", "/Applications/MobileSafari.app", "/usr/lib", "/usr/lib/libSystem.B.dylib", "/System/Library/LaunchDaemons", "/private/var/mobile"]

        #expect(JailbreakChecks.hasSuspiciousPaths { paths.contains($0) } == false)
    }

    @Test(arguments: ["/var/jb/usr/lib/ellekit/ElleKit.dylib", "/Library/MobileSubstrate/MobileSubstrate.dylib", "/usr/lib/libhooker.dylib", "/usr/lib/FridaGadget.dylib"])
    func injectedLibraries(path: String) {
        #expect(JailbreakChecks.isSuspiciousLibrary(path))
    }

    @Test(arguments: ["/usr/lib/libSystem.B.dylib", "/usr/lib/libobjc.A.dylib", "/usr/lib/swift/libswiftCore.dylib", "/System/Library/Frameworks/UIKit.framework/UIKit"])
    func stockLibraries(path: String) {
        #expect(JailbreakChecks.isSuspiciousLibrary(path) == false)
    }
}
