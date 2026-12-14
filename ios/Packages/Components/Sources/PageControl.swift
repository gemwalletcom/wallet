// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct PageControl: UIViewRepresentable {
    private let numberOfPages: Int
    @Binding private var currentPage: Int

    public init(numberOfPages: Int, currentPage: Binding<Int>) {
        self.numberOfPages = numberOfPages
        _currentPage = currentPage
    }

    public func makeCoordinator() -> Coordinator {
        Coordinator(currentPage: $currentPage)
    }

    public func makeUIView(context: Context) -> UIPageControl {
        let control = UIPageControl()
        control.pageIndicatorTintColor = UIColor(Colors.grayLight)
        control.currentPageIndicatorTintColor = UIColor(Colors.blue)
        control.addTarget(context.coordinator, action: #selector(Coordinator.onChange(_:)), for: .valueChanged)
        return control
    }

    public func updateUIView(_ control: UIPageControl, context: Context) {
        context.coordinator.currentPage = $currentPage
        control.numberOfPages = numberOfPages
        control.currentPage = currentPage
    }

    public final class Coordinator: NSObject {
        var currentPage: Binding<Int>

        init(currentPage: Binding<Int>) {
            self.currentPage = currentPage
        }

        @MainActor
        @objc func onChange(_ control: UIPageControl) {
            withAnimation {
                currentPage.wrappedValue = control.currentPage
            }
        }
    }
}
