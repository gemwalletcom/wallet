// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import protocol Gemstone.GemNotificationPermissions
import protocol Gemstone.GemPreferencesServiceProtocol
import UIKit

public final class GemstoneNotificationPermissions: GemNotificationPermissions, Sendable {
    private let preferencesService: any GemPreferencesServiceProtocol
    private let systemPrompt: SystemPrompt

    public init(preferencesService: any GemPreferencesServiceProtocol, systemPrompt: SystemPrompt) {
        self.preferencesService = preferencesService
        self.systemPrompt = systemPrompt
    }

    public func isAvailable() -> Bool {
        true
    }

    public func isGranted() async -> Bool {
        await UNUserNotificationCenter.current().notificationSettings().authorizationStatus.isAuthorized
    }

    public func requestPermissionsOrOpenSettings() async throws -> Bool {
        switch await preferencesService.notificationPrompt(isGranted: isGranted()) {
        case .enable:
            await registerForRemoteNotifications()
            return true
        case .request:
            return try await requestAuthorization()
        case .openSettings:
            await openSettings()
            return false
        }
    }
}

extension GemstoneNotificationPermissions {
    private func requestAuthorization() async throws -> Bool {
        let result = try await systemPrompt.presenting {
            try await UNUserNotificationCenter.current().requestAuthorization(options: [.badge, .sound, .alert])
        }
        await registerForRemoteNotifications()
        return result
    }

    @MainActor
    private func openSettings() async {
        guard let url = URL(string: UIApplication.openSettingsURLString), UIApplication.shared.canOpenURL(url) else { return }
        _ = await UIApplication.shared.open(url)
    }

    @MainActor
    private func registerForRemoteNotifications() {
        UIApplication.shared.registerForRemoteNotifications()
    }
}
