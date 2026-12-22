// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemCurrencyRow
import struct Gemstone.GemGroup
import class Gemstone.GemPreferencesService
import GemstonePrimitives
import GemstonePrimitivesTestKit
import Primitives
@testable import Settings
import Testing

@MainActor
struct CurrencySceneViewModelTests {
    @Test
    func searchUsesGemstoneSections() async {
        let preferences = GemPreferencesService(store: GemPreferencesStoreMock())
        let service = GemCurrencyServiceMock(preferencesService: preferences)
        let viewModel = CurrencySceneViewModel(service: service)
        service.groupsValue = [
            GemGroup(id: "All", title: .sectionTitle(title: .all), footer: .none, items: [.currency(row: GemCurrencyRow(currency: Currency.ars.toGem(), title: "ARS", isSelected: false))]),
        ]

        #expect(viewModel.list == nil)
        viewModel.searchQuery = " arS "
        await viewModel.refreshSections()
        #expect(viewModel.list?.groups == service.groupsValue)
        #expect(viewModel.list?.phase == .rows)
        viewModel.searchQuery = ""
        await viewModel.refreshSections()
        #expect(viewModel.list?.groups == service.groupsValue)
        #expect(service.queries == [" arS ", ""])
    }

    @Test(arguments: [Currency.ars, .ron, .gel, .amd, .mdl])
    func setNewCurrency(currency: Currency) async throws {
        let preferences = GemPreferencesService(store: GemPreferencesStoreMock())
        let service = GemCurrencyServiceMock(preferencesService: preferences)
        let viewModel = CurrencySceneViewModel(service: service)

        try await viewModel.setCurrency(currency.toGem())

        #expect(service.setCurrencies == [currency.toGem()])
        #expect(preferences.getCurrency() == currency.toGem())
    }

    @Test
    func aFailedChangeLeavesTheStoredCurrency() async {
        let preferences = GemPreferencesService(store: GemPreferencesStoreMock())
        let viewModel = CurrencySceneViewModel(service: GemCurrencyServiceMock(preferencesService: preferences, error: AnyError("offline")))

        await #expect(throws: (any Error).self) {
            try await viewModel.setCurrency(Currency.ars.toGem())
        }
        #expect(preferences.getCurrency() == Currency.usd.toGem())
    }
}
