// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import func Gemstone.emptyState
import enum Gemstone.GemListPhase
import enum Gemstone.GemLoadState
import enum Gemstone.GemSupportAttachmentRow
import protocol Gemstone.GemSupportServiceProtocol
import func Gemstone.listPhase
import func Gemstone.supportAttachment
import GemstonePrimitives
import GemstoneServices
import Localization
import PhotosUI
import Primitives
import PrimitivesComponents
import Store
import SwiftUI

@Observable
@MainActor
public final class SupportChatSceneViewModel {
    private let service: any GemSupportServiceProtocol
    private let typing: ObservableSupportTyping
    let query: ObservableQuery<SupportMessagesQuery>
    private let walletId: WalletId
    var attachment: SupportAttachment?
    var isPresentingTransactions = false
    var previewURL: URL?
    var isPresentingAlertMessage: AlertMessage?

    private var loadState: GemLoadState = .loading

    public init(service: any GemSupportServiceProtocol, typing: ObservableSupportTyping, walletId: WalletId) {
        self.service = service
        self.typing = typing
        self.walletId = walletId
        query = ObservableQuery(SupportMessagesQuery(), initialValue: [])
    }

    var title: String { Localized.Settings.support }
    var phase: GemListPhase {
        listPhase(state: loadState, hasRows: !query.value.isEmpty, empty: emptyState(kind: .support))
    }

    var typingAgentName: String? { typing.agent?.name }

    var shownAttachment: GemSupportAttachmentRow? {
        attachment.map { supportAttachment(attachment: $0.toGem()) }
    }

    @ObservationIgnored
    private(set) lazy var inputBarModel = SupportMessageInputBarViewModel(
        onSendText: { [weak self] in self?.onSendText($0) },
        onSendImages: { [weak self] in self?.onSendImages($0) },
        onAttachTransaction: { [weak self] in self?.isPresentingTransactions = true },
    )

    @ObservationIgnored
    private(set) lazy var transactionsModel = SupportTransactionsSceneViewModel(walletId: walletId) { [weak self] in self?.onSelectTransaction($0) }

    var days: [SupportChatDay] {
        SupportChatDayBuilder(messages: query.value).build()
    }

    func load() async {
        loadState = await service.refresh(messages: query.value.map { $0.toGem() })
    }

    func enableNotificationsForSupport() async {
        guard case let .notRegistered(error) = await service.enableNotifications()?.result else { return }
        isPresentingAlertMessage = AlertMessage(message: error.text)
    }

    func onScenePhaseChange(_: ScenePhase, _ newPhase: ScenePhase) {
        switch newPhase {
        case .active: Task { await load() }
        case .inactive, .background: break
        @unknown default: break
        }
    }

    func onDisappear() {
        typing.clear()
    }

    func sendText(_ content: String) async {
        await alertOnFailure {
            let attached = attachment?.toGem()
            attachment = nil
            try await service.sendText(content: content, attachment: attached)
        }
    }

    func sendImages(_ items: [PhotosPickerItem]) async {
        for item in items {
            await alertOnFailure {
                guard let attachment = try await item.imageAttachment() else {
                    throw AnyError(Localized.Errors.notSupported)
                }
                try await service.sendImage(image: attachment)
            }
        }
    }

    func retry(_ message: SupportMessage) async {
        await alertOnFailure {
            try await service.retryMessage(message: message.toGem())
        }
    }

    func openPreview(_ image: SupportMessageImage) async {
        guard let url = image.url.asURL else { return }
        await alertOnFailure {
            previewURL = try await URL(fileURLWithPath: service.imageFile(url: url.absoluteString))
        }
    }
}

// MARK: - Actions

extension SupportChatSceneViewModel {
    func onRetry(_ message: SupportMessage) {
        Task { await retry(message) }
    }

    func onOpenPreview(_ image: SupportMessageImage) {
        Task { await openPreview(image) }
    }

    func onRemoveAttachment() {
        attachment = nil
    }

    func onSelectTransaction(_ item: TransactionListItem) {
        attachment = .transaction(item)
    }
}

// MARK: - Private

private extension SupportChatSceneViewModel {
    func onSendText(_ content: String) {
        Task { await sendText(content) }
    }

    func onSendImages(_ items: [PhotosPickerItem]) {
        Task { await sendImages(items) }
    }

    func alertOnFailure(_ operation: () async throws -> Void) async {
        do {
            try await operation()
        } catch {
            isPresentingAlertMessage = AlertMessage(error: error)
        }
    }
}
