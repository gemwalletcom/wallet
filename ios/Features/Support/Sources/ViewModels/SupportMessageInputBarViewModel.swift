// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import Localization
import PhotosUI
import Primitives
import SwiftUI

@Observable
@MainActor
final class SupportMessageInputBarViewModel {
    var text: String = ""
    var selectedItems: [PhotosPickerItem] = []
    var isPresentingPhotos = false

    private let onSendText: (String) -> Void
    private let onSendImages: ([PhotosPickerItem]) -> Void
    private let onAttachTransaction: () -> Void

    init(
        onSendText: @escaping (String) -> Void,
        onSendImages: @escaping ([PhotosPickerItem]) -> Void,
        onAttachTransaction: @escaping () -> Void,
    ) {
        self.onSendText = onSendText
        self.onSendImages = onSendImages
        self.onAttachTransaction = onAttachTransaction
    }

    var placeholder: String { Localized.Support.messagePlaceholder }
    var photoTitle: String { Localized.Library.selectFromPhotoLibrary }
    var transactionTitle: String { Localized.Activity.title }
    var canSend: Bool { trimmedText.isNotEmpty }
    private var trimmedText: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    func send() {
        guard canSend else { return }
        onSendText(trimmedText)
        text = ""
    }

    func sendSelectedImages() {
        guard selectedItems.isNotEmpty else { return }
        let items = selectedItems
        selectedItems = []
        onSendImages(items)
    }

    func onSelectPhoto() {
        isPresentingPhotos = true
    }

    func onSelectTransaction() {
        onAttachTransaction()
    }
}
