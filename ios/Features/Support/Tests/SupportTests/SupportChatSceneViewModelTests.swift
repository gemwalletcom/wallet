// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import func Gemstone.emptyState
import enum Gemstone.GemErrorText
import struct Gemstone.GemPushState
import GemstonePrimitivesTestKit
import GemstoneServices
import Localization
import Primitives
import PrimitivesComponents
import PrimitivesTestKit
@testable import Store
@testable import Support
import SupportTestKit
import Testing

@MainActor
struct SupportChatSceneViewModelTests {
    @Test
    func aFailedPushRegistrationShowsOnTheChat() async {
        let service = GemSupportServiceMock()
        service.pushState = GemPushState(isEnabled: true, result: .notRegistered(error: GemErrorText.networkOffline))
        let model = SupportChatSceneViewModel.mock(service: service)

        await model.enableNotificationsForSupport()

        #expect(service.enableNotificationsCalls == 1)
        #expect(model.isPresentingAlertMessage?.message == GemErrorText.networkOffline.text)
    }

    @Test
    func anAttachedTransactionGoesWithTheFirstMessageOnly() async {
        let service = GemSupportServiceMock()
        let attachment = SupportAttachment.transaction(.mock())
        let model = SupportChatSceneViewModel.mock(service: service, attachment: attachment)

        #expect(model.inputBarModel.text == Localized.Support.transactionDraft)
        #expect(model.shownAttachment != nil)

        await model.sendText("Help")
        await model.sendText("Thanks")

        #expect(service.sentAttachments == [attachment.toGem(), nil])
        #expect(model.shownAttachment == nil)
        #expect(SupportChatSceneViewModel.mock().inputBarModel.text.isEmpty)
    }

    @Test
    func anEmptyChatSaysSo() {
        let model = SupportChatSceneViewModel.mock()

        #expect(model.phase == .empty(state: emptyState(kind: .support)))
        #expect(model.days.isEmpty)
    }

    @Test
    func theDaysGroupTheStoredMessages() {
        let model = SupportChatSceneViewModel.mock()
        model.query.value = [.mock(id: "a"), .mock(id: "b")]

        #expect(model.phase == .rows)
        #expect(model.days.count == 1)
    }

    @Test
    func loadingHandsCoreTheMessagesShown() async {
        let service = GemSupportServiceMock()
        let model = SupportChatSceneViewModel.mock(service: service)
        model.query.value = [.mock(id: "a"), .mock(id: "b")]

        await model.load()

        #expect(service.refreshedMessageIds == [["a", "b"]])
    }

    @Test
    func aFailedSyncShowsTheErrorInsteadOfTheEmptyChat() async {
        let service = GemSupportServiceMock()
        service.syncError = AnyError("offline")
        let model = SupportChatSceneViewModel.mock(service: service)

        await model.load()

        #expect(model.phase == .error(error: .Api(msg: "offline")), "an empty chat that failed to load is not an empty chat")
        #expect(model.isPresentingAlertMessage == nil)
    }

    @Test
    func aFailedSyncKeepsTheMessagesAlreadyShown() async {
        let service = GemSupportServiceMock()
        service.syncError = AnyError("offline")
        let model = SupportChatSceneViewModel.mock(service: service)
        model.query.value = [.mock(id: "a", sender: .user)]

        await model.load()

        #expect(model.phase == .rows)
    }

    @Test
    func sendingTextReachesTheService() async {
        let service = GemSupportServiceMock()
        let model = SupportChatSceneViewModel.mock(service: service)

        await model.sendText("hello")

        #expect(service.sentTexts == ["hello"])
        #expect(model.isPresentingAlertMessage == nil)
    }

    @Test
    func aFailedSendShowsTheError() async {
        let service = GemSupportServiceMock()
        service.sendError = AnyError("message rejected")
        let model = SupportChatSceneViewModel.mock(service: service)

        await model.sendText("hello")

        #expect(model.isPresentingAlertMessage?.message == "message rejected")
    }

    @Test
    func retryingSendsTheMessageAgain() async {
        let service = GemSupportServiceMock()
        let model = SupportChatSceneViewModel.mock(service: service)

        await model.retry(.mock(id: "failed", status: .failed))

        #expect(service.retriedMessageIds == ["failed"])
    }

    @Test
    func openingAnImagePreviewAsksForTheLocalFile() async {
        let service = GemSupportServiceMock()
        let model = SupportChatSceneViewModel.mock(service: service)
        let image = SupportMessageImage.mock(url: "https://gemwallet.com/a.png")

        await model.openPreview(image)

        #expect(service.requestedImageUrls == ["https://gemwallet.com/a.png"])
        #expect(model.previewURL?.path == "/tmp/support.png")
    }

    @Test
    func anImageWithNoUsableUrlIsIgnored() async {
        let service = GemSupportServiceMock()
        let model = SupportChatSceneViewModel.mock(service: service)
        let image = SupportMessageImage.mock(url: "")

        await model.openPreview(image)

        #expect(service.requestedImageUrls.isEmpty)
        #expect(model.previewURL == nil)
    }

    @Test
    func leavingTheSceneClearsTheTypingAgent() {
        let typing = ObservableSupportTyping()
        typing.update(SupportTyping(status: .on, agent: .mock(name: "Gemma")))
        let model = SupportChatSceneViewModel.mock(typing: typing)

        #expect(model.typingAgentName == "Gemma")

        model.onDisappear()

        #expect(model.typingAgentName == nil)
    }
}
