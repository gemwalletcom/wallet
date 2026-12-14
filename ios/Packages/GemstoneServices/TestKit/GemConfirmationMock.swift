// Copyright (c). Gem Wallet. All rights reserved.

public import struct Gemstone.AddressName
public import typealias Gemstone.AssetId
public import typealias Gemstone.Chain
public import protocol Gemstone.GemConfirmationProtocol
public import enum Gemstone.GemConfirmError
public import struct Gemstone.GemConfirmErrorInfo
public import enum Gemstone.GemConfirmFeeSelection
public import struct Gemstone.GemConfirmHeader
public import struct Gemstone.GemConfirmLoad
public import enum Gemstone.GemConfirmRowContent
public import struct Gemstone.GemConfirmScreen
public import enum Gemstone.GemConfirmSection
public import struct Gemstone.GemConfirmViewState
public import struct Gemstone.GemFeeRateRows
public import enum Gemstone.GemKeystoreAuthentication
public import enum Gemstone.GemListRow
public import struct Gemstone.GemNetworkFeeScreen
public import struct Gemstone.GemNumberFormat
public import enum Gemstone.GemSubmitResult
public import struct Gemstone.GemTransferData
public import typealias Gemstone.PerpetualModifyConfirmData
import func Gemstone.confirmErrorInfo
import typealias Gemstone.Currency
import struct Gemstone.GemConfirmButton
import enum Gemstone.GemConfirmDetails
import struct Gemstone.GemConfirmFeeRow
import func Gemstone.perpetualConfirmDetails
import func Gemstone.swapQuoteDetails
import GemstonePrimitivesTestKit
import Primitives

public final class GemConfirmationMock: GemConfirmationProtocol, @unchecked Sendable {
    private let initialState: GemConfirmLoad
    private let loadResult: Result<GemConfirmLoad, any Error>
    private let executeResult: Result<GemSubmitResult, any Error>
    private let authenticationValue: GemKeystoreAuthentication
    private let rows: (Gemstone.AddressName?) -> [GemConfirmRowContent]
    private let selection: GemTransferData?
    private let feeRates: GemFeeRateRows?
    private let warnings: [GemListRow]
    private let changesPaymentAsset: Bool
    private var loaded: GemConfirmLoad?
    private var selected: GemTransferData?
    public private(set) var paymentAssetId: AssetId?
    public var onLoad: (@MainActor () -> Void)?

    public init(
        state: GemConfirmLoad = .mock(),
        load: Result<GemConfirmLoad, any Error> = .success(.mock()),
        execute: Result<GemSubmitResult, any Error> = .success(.signed(data: [], message: nil)),
        authentication: GemKeystoreAuthentication = .none,
        rows: @escaping (Gemstone.AddressName?) -> [GemConfirmRowContent] = { _ in [] },
        selection: GemTransferData? = nil,
        feeRates: GemFeeRateRows? = nil,
        warnings: [GemListRow] = [],
        changesPaymentAsset: Bool = true,
    ) {
        initialState = state
        loadResult = load
        executeResult = execute
        authenticationValue = authentication
        self.rows = rows
        self.selection = selection
        self.feeRates = feeRates
        self.warnings = warnings
        self.changesPaymentAsset = changesPaymentAsset
    }

    var headerValue: GemConfirmHeader = .mock()

    public func screen() -> GemConfirmScreen {
        .mock()
    }

    public func changeFee(selection _: GemConfirmFeeSelection) -> Bool {
        true
    }

    public func changeFeeAsset(assetId _: AssetId) -> Bool {
        true
    }

    public func changePaymentAsset(assetId: AssetId) -> Bool {
        guard changesPaymentAsset else { return false }
        paymentAssetId = assetId
        return true
    }

    public func header(screen _: GemConfirmScreen) -> GemConfirmHeader {
        headerValue
    }

    public func viewState(screen: GemConfirmScreen) -> GemConfirmViewState {
        let simulation = loaded?.simulation.simulation
        let warnings = loaded?.simulation.warnings ?? warnings
        let sections: [GemConfirmSection?] = [
            .header,
            .details(rows: rows(loaded?.addressName)),
            warnings.isEmpty ? nil : .warnings(rows: warnings),
            simulation.flatMap { $0.primaryFields.isEmpty ? nil : .payload(primary: $0.primaryFields, secondary: $0.secondaryFields) },
            simulation.flatMap { $0.balanceChanges.isEmpty ? nil : .balanceChanges(rows: $0.balanceChanges) },
            transfer().verification() == nil ? .networkFee : .verification,
            loadError(screen: screen).map { .error(error: $0) },
        ]
        return GemConfirmViewState(
            button: button(screen: screen),
            feeRow: feeRow(screen: screen),
            details: details(),
            title: transfer().title(),
            verification: transfer().verification(),
            sections: sections.compactMap(\.self),
            sheet: screen.presentsSheet() ? loadError(screen: screen).flatMap(errorInfo(error:)) : nil,
        )
    }

    private func loadError(screen: GemConfirmScreen) -> GemConfirmError? {
        screen.failure.flatMap { $0.stage == .load ? $0.error : nil }
    }

    private func button(screen: GemConfirmScreen) -> GemConfirmButton {
        var button = screen.button()
        if button.kind == .confirm, button.state == .enabled {
            button.icon = authenticationValue
        }
        return button
    }

    private func details() -> GemConfirmDetails? {
        switch transfer().inputType {
        case let .swap(fromAsset, toAsset, swapData):
            .swap(details: swapQuoteDetails(quote: swapData.quote, fromAsset: fromAsset, toAsset: toAsset, fromPrice: nil, toPrice: nil, currency: currency))
        case let .perpetual(asset, perpetualType):
            perpetualConfirmDetails(asset: asset, perpetualType: perpetualType).map { .perpetual(details: $0) }
        case .transfer, .deposit, .withdrawal, .stake, .tokenApprove, .generic, .payment, .transferNft, .account, .earn:
            nil
        }
    }

    private func feeRow(screen: GemConfirmScreen) -> GemConfirmFeeRow {
        GemConfirmFeeRow(
            title: .networkFee,
            value: screen.feeValue(load: loaded),
            info: .networkFee(asset: loaded?.feeAsset ?? transfer().feeAsset()),
            link: feeRates != nil ? .enabled : .none,
        )
    }

    public func networkFeeScreen(format _: GemNumberFormat) -> GemNetworkFeeScreen? {
        feeRates.map { GemNetworkFeeScreen.mock(fee: loaded?.fee?.formatted, additionalFees: loaded?.fee?.additionalFees ?? [], rates: $0) }
    }

    public func transfer() -> GemTransferData {
        selected ?? (loaded ?? initialState).transfer
    }

    public func state() async throws -> GemConfirmLoad {
        let state = loaded ?? initialState
        loaded = state
        return state
    }

    public func load() async throws -> GemConfirmLoad {
        await onLoad?()
        if paymentAssetId != nil {
            selected = selection
        }
        loaded = try loadResult.get()
        return try loadResult.get()
    }

    public func submit() async throws -> GemSubmitResult {
        try executeResult.get()
    }

    private var currency: Currency {
        Primitives.Currency.usd.toGem()
    }

    public func errorInfo(error: GemConfirmError) -> GemConfirmErrorInfo? {
        let state = loaded ?? initialState
        return confirmErrorInfo(
            error: error,
            prices: state.metadata.prices,
            currency: currency,
            inputAssetId: transfer().inputAsset().id,
            feeAssetId: state.feeAsset.id,
        )
    }

    public func autocloseRow(data _: PerpetualModifyConfirmData) -> GemListRow? {
        nil
    }
}
