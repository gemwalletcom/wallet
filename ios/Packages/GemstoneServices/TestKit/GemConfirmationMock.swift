// Copyright (c). Gem Wallet. All rights reserved.

public import typealias Gemstone.AssetId
public import protocol Gemstone.GemConfirmationProtocol
public import enum Gemstone.GemConfirmError
public import struct Gemstone.GemConfirmErrorInfo
public import enum Gemstone.GemConfirmFeeSelection
public import struct Gemstone.GemConfirmSnapshot
public import enum Gemstone.GemSubmitOutcome
public import struct Gemstone.GemSubmitResult
import func Gemstone.confirmErrorInfo
import GemstonePrimitives
import GemstonePrimitivesTestKit
import Primitives

public final class GemConfirmationMock: GemConfirmationProtocol, @unchecked Sendable {
    public enum Call: Equatable {
        case selectFee(GemConfirmFeeSelection)
        case selectFeeAsset(AssetId)
        case selectPaymentAsset(AssetId)
        case reload
        case refresh
        case preload(UInt64)
        case load(UInt64)
        case sheetShown(UInt64)
        case prepareSubmit(UInt64)
        case cancelSubmit
        case submit
    }

    public var current: GemConfirmSnapshot
    public var script: [GemConfirmSnapshot]
    public var isSubmitPrepared: Bool
    public var outcome: GemSubmitOutcome
    public private(set) var calls: [Call] = []

    public init(
        current: GemConfirmSnapshot = .mock(),
        script: [GemConfirmSnapshot] = [],
        isSubmitPrepared: Bool = true,
        outcome: GemSubmitOutcome = .done(result: GemSubmitResult(transactionId: nil, message: nil)),
    ) {
        self.current = current
        self.script = script
        self.isSubmitPrepared = isSubmitPrepared
        self.outcome = outcome
    }

    public func snapshot() -> GemConfirmSnapshot {
        current
    }

    public func errorInfo(error: GemConfirmError) -> GemConfirmErrorInfo? {
        confirmErrorInfo(
            error: error,
            prices: [],
            currency: Primitives.Currency.usd.toGem(),
            inputAssetId: current.transfer.inputAsset().id,
            feeAssetId: current.transfer.chain.asset.id,
        )
    }

    public func reload() {
        answer(.reload)
    }

    public func refresh() {
        answer(.refresh)
    }

    public func selectFee(selection: GemConfirmFeeSelection) {
        answer(.selectFee(selection))
    }

    public func selectFeeAsset(assetId: AssetId) {
        answer(.selectFeeAsset(assetId))
    }

    public func selectPaymentAsset(assetId: AssetId) {
        answer(.selectPaymentAsset(assetId))
    }

    public func preload(revision: UInt64) async {
        answer(.preload(revision))
    }

    public func load(revision: UInt64) async {
        answer(.load(revision))
    }

    public func sheetShown(revision: UInt64) {
        answer(.sheetShown(revision))
    }

    public func prepareSubmit(revision: UInt64) -> Bool {
        answer(.prepareSubmit(revision))
        return isSubmitPrepared
    }

    public func cancelSubmit() {
        answer(.cancelSubmit)
    }

    public func submit() async -> GemSubmitOutcome {
        answer(.submit)
        return outcome
    }

    private func answer(_ call: Call) {
        calls.append(call)
        guard !script.isEmpty else { return }
        current = script.removeFirst()
    }
}
