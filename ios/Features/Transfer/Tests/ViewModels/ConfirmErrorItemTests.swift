// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemBalanceRequirement
import enum Gemstone.GemConfirmError
import enum Gemstone.GemConfirmSection
import GemstonePrimitives
import GemstonePrimitivesTestKit
import GemstoneServicesTestKit
import Localization
@testable import Primitives
import PrimitivesTestKit
import Testing
@testable import Transfer
@testable import TransferTestKit

@MainActor
struct ConfirmErrorItemTests {
    @Test
    func loadFailureFillsTheList() {
        let error = GemConfirmError.Load(msg: "test error")
        let item = errorItem([.error(error: error, info: nil)])

        guard case let .error(title, errorValue, onInfoAction)? = item else {
            Issue.record("Expected .error")
            return
        }
        #expect(title == Localized.Errors.errorOccurred)
        #expect(errorValue as? GemConfirmError == error)
        #expect(onInfoAction == nil)
    }

    @Test
    func transferFailure() {
        let error = GemConfirmError.InsufficientBalance(asset: Asset.mock().toGem(), requirement: GemBalanceRequirement(required: 1, available: 0, shortfall: 1))
        let item = errorItem([.error(error: error, info: GemConfirmationMock().errorInfo(error: error))])

        guard case let .error(_, _, onInfoAction)? = item else {
            Issue.record("Expected .error")
            return
        }
        #expect(onInfoAction != nil)
    }

    private func errorItem(_ sections: [GemConfirmSection]) -> ConfirmTransferItemModel? {
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(viewState: .mock(sections: sections))))
        return model.sections.first?.values.first.map(model.itemModel)
    }
}
