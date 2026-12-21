// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import enum Gemstone.GemListRow
import GemstonePrimitives
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import Primitives
import PrimitivesComponents
import PrimitivesTestKit
import Store
import Testing
@testable import Transfer
import TransferTestKit

@MainActor
struct ConfirmSubmissionTests {
    @Test
    func confirmReportsTheRequestedTransactionHash() async {
        let reported = ReportedValues()

        let request = ConfirmTransferRequest.mock(delegate: { reported.append(try? $0.get()) })
        await ConfirmTransferSceneViewModel.mock(
            request: request,
            confirmation: GemConfirmationMock(outcome: .done(result: .sent(hashes: ["hash-1", "hash-2"], message: nil))),
        ).submit()

        #expect(reported.values == ["hash-2"])
    }

    @Test
    func confirmReportsSignedDataWithoutTracking() async {
        let reported = ReportedValues()

        let request = ConfirmTransferRequest.mock(delegate: { reported.append(try? $0.get()) })
        await ConfirmTransferSceneViewModel.mock(request: request, confirmation: GemConfirmationMock(outcome: .done(result: .signed(data: ["signed"], message: nil)))).submit()

        #expect(reported.values == ["signed"])
    }

    @Test
    func partialBroadcastReportsNothingAndShowsTheError() async {
        let reported = ReportedValues()
        let request = ConfirmTransferRequest.mock(delegate: { reported.append(try? $0.get()) })
        let model = ConfirmTransferSceneViewModel.mock(
            request: request,
            confirmation: GemConfirmationMock(outcome: .partial(error: .PartialBroadcast(hashes: ["hash-1"], msg: "second leg failed"))),
        )

        await model.submit()

        #expect(reported.values.isEmpty)
        #expect(model.isPresentingAlertMessage != nil)
    }

    @Test
    func cancelledSignerShowsNothing() async {
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(outcome: .cancelled))

        await model.submit()

        #expect(model.isPresentingAlertMessage == nil)
    }

    @Test
    func simulationStateKeepsPrimaryAndSecondaryFieldsApart() {
        let primary = GemListRow.field(title: .rowTitle(title: .contract), value: .text(text: "0x1"))
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(
            viewState: .mock(sections: [.payload(primary: [primary], secondary: [])]),
        )))

        #expect(model.sections.first?.values == [.payload(primary: [primary], secondary: [])])
    }

    @Test
    func simulationStateMapsBalanceChanges() {
        let change = GemListRow.assetChange(
            name: "Tether",
            icon: .mock(),
            amount: .mock(value: 1, unit: .currency(code: "USD"), display: .number(precision: .fraction(min: 2, max: 2)), notation: .signed, tone: .plain, rounding: .toNearest),
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(
            viewState: .mock(sections: [.balanceChanges(rows: [change])]),
        )))

        #expect(model.sections.first?.values == [.balanceChange(0, change)])
    }
}

private final class ReportedValues: @unchecked Sendable {
    private let lock = NSLock()
    private var storage: [String] = []

    var values: [String] { lock.withLock { storage } }

    func append(_ value: String?) {
        guard let value else { return }
        lock.withLock { storage.append(value) }
    }
}
