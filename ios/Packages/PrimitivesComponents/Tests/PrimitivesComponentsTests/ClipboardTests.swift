import func Gemstone.addressCopy
import func Gemstone.privateKeyCopy
import func Gemstone.secretPhraseCopy
import GemstonePrimitives
import Primitives
@testable import PrimitivesComponents
import Testing
import UIKit

struct ClipboardTests {
    @Test
    func pasteboardOptionsNil() {
        let options = Clipboard.pasteboardOptions(expirationTime: nil)

        #expect(options.isEmpty)
    }

    @Test
    func pasteboardOptionsWithExpiration() throws {
        let start = Date()
        let options = Clipboard.pasteboardOptions(expirationTime: 60)
        let end = Date()

        let expirationDate = try #require(options[.expirationDate] as? Date)
        #expect(options[.localOnly] as? Bool == true)
        #expect((start.addingTimeInterval(60) ... end.addingTimeInterval(60)).contains(expirationDate))
    }

    @Test
    func aSecretExpiresAndAnAddressStays() {
        #expect(Clipboard.expirationTime(secretPhraseCopy(words: [])) == 60)
        #expect(Clipboard.expirationTime(privateKeyCopy(key: "")) == 60)
        #expect(Clipboard.expirationTime(addressCopy(chain: Chain.ethereum.toGem(), address: "")) == nil)
    }
}
