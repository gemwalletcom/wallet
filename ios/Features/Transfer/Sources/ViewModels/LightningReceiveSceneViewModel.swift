// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import protocol Gemstone.GemLightningServiceProtocol
import struct Gemstone.GemLightningReceive
import enum Gemstone.GemServiceError
import Localization
import Primitives
import PrimitivesComponents
import SwiftUI

@Observable
@MainActor
public final class LightningReceiveSceneViewModel: Sendable {
    private let service: any GemLightningServiceProtocol
    private let walletId: WalletId
    private let onComplete: (ToastMessage) -> Void
    private let generator = QRCodeGenerator()

    var state: LightningReceiveState = .loading
    var renderedImage: UIImage?
    var isPresentingCopyToast = false

    public init(service: any GemLightningServiceProtocol, walletId: WalletId, onComplete: @escaping (ToastMessage) -> Void) {
        self.service = service
        self.walletId = walletId
        self.onComplete = onComplete
    }

    var title: String {
        Localized.Wallet.receive
    }

    var copyTitle: String {
        Localized.Common.copy
    }

    var unlockTitle: String {
        Localized.Lock.unlock
    }

    var unavailableTitle: String {
        Localized.Common.notAvailable
    }

    var tryAgainTitle: String {
        Localized.Common.tryAgain
    }

    func expirationText(_ receive: GemLightningReceive) -> String {
        "\(Localized.Common.expiration): \(TransactionDateFormatter(date: receive.expiresAt).section)"
    }
}

// MARK: - Business Logic

extension LightningReceiveSceneViewModel {
    func onLoad() async {
        do {
            let receive = try await service.receive(walletId: walletId)
            let image = await generator.generate(from: receive.qr, size: CGSize(width: ReceiveQRCodeCard.largeSize, height: ReceiveQRCodeCard.largeSize))
            guard !Task.isCancelled else { return }
            renderedImage = image
            state = .ready(receive)
        } catch GemServiceError.Cancelled {
            state = .locked
        } catch {
            debugLog("lightning receive: \(error)")
            state = .unavailable
        }
    }

    func onRefresh() async {
        guard case let .ready(receive) = state else { return }
        do {
            let receiveState = try await service.receiveState(walletId: walletId, invoice: receive.copy.value)
            guard state == .ready(receive) else { return }
            switch receiveState {
            case .pending: break
            case .expired: await onLoad()
            case .received: onComplete(.success(Localized.Transaction.Title.received))
            }
        } catch GemServiceError.Cancelled {
            state = .locked
        } catch {
            debugLog("lightning receive: payment check failed: \(error)")
        }
    }

    func onCopy() {
        isPresentingCopyToast = true
    }
}
