// Copyright (c). Gem Wallet. All rights reserved.

public import typealias Gemstone.AssetId
public import protocol Gemstone.GemConfirmationProtocol
public import enum Gemstone.GemConfirmError
public import struct Gemstone.GemConfirmErrorInfo
public import enum Gemstone.GemConfirmFeeSelection
public import struct Gemstone.GemConfirmSnapshot
public import enum Gemstone.GemSubmitOutcome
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
        case startSend(UInt64)
        case cancelSend
        case submit
    }

    public var current: GemConfirmSnapshot
    public var script: [GemConfirmSnapshot]
    public var sendStarts: Bool
    public var outcome: GemSubmitOutcome
    public private(set) var calls: [Call] = []

    public init(
        current: GemConfirmSnapshot = .mock(),
        script: [GemConfirmSnapshot] = [],
        sendStarts: Bool = true,
        outcome: GemSubmitOutcome = .done(result: .signed(data: [], message: nil)),
    ) {
        self.current = current
        self.script = script
        self.sendStarts = sendStarts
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

    public func startSend(revision: UInt64) -> Bool {
        answer(.startSend(revision))
        return sendStarts
    }

    public func cancelSend() {
        answer(.cancelSend)
    }

    public func submit() async -> GemSubmitOutcome {
        answer(.submit)
        return outcome
    }

    private func answer(_ call: Call) {
        calls.append(call)
        advance()
    }

    private func advance() {
        guard !script.isEmpty else { return }
        current = script.removeFirst()
    }
}
