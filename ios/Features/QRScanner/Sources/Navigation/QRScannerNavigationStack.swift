// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Localization
import Primitives
import SwiftUI

public struct QRScannerNavigationStack: View {
    private let scanType: QRScanType

    let action: (String) -> Void

    public init(scanType: QRScanType, action: @escaping (String) -> Void) {
        self.scanType = scanType
        self.action = action
    }

    public var body: some View {
        NavigationStack {
            QRScannerScene(model: QRScannerSceneViewModel(scanType: scanType, action: action))
                .navigationTitle(Localized.Wallet.scan)
                .navigationBarTitleDisplayMode(.inline)
                .toolbarDismissItem()
        }
    }
}
