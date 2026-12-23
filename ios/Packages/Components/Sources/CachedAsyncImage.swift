// Copyright (c). Gem Wallet. All rights reserved.

import SwiftUI

public struct CachedAsyncImage<Content: View>: View {
    @State private var phase: AsyncImagePhase
    @State private var shownRequest: ImageRequest?

    private let request: ImageRequest?
    private let content: (AsyncImagePhase) -> Content

    public init(url: URL?, size: CGFloat? = nil, scale: CGFloat = 1, @ViewBuilder content: @escaping (AsyncImagePhase) -> Content) {
        let request = url.map { ImageRequest(url: $0, maxPixelSize: size.map { $0 * scale }, scale: scale) }
        let cached = request.flatMap(ImageLoader.shared.cached)
        self.request = request
        self.content = content
        _phase = State(wrappedValue: cached.map { .success(Image(uiImage: $0)) } ?? .empty)
        _shownRequest = State(wrappedValue: cached == nil ? nil : request)
    }

    public init<I: View, P: View>(
        url: URL?,
        size: CGFloat? = nil,
        scale: CGFloat = 1,
        @ViewBuilder content: @escaping (Image) -> I,
        @ViewBuilder placeholder: @escaping () -> P,
    ) where Content == _ConditionalContent<I, P> {
        self.init(url: url, size: size, scale: scale) { phase in
            if case let .success(image) = phase {
                content(image)
            } else {
                placeholder()
            }
        }
    }

    public var body: some View {
        ZStack {
            content(phase)
        }
        .task(id: request) { await load() }
    }

    private func load() async {
        guard let request else {
            showEmpty()
            return
        }
        guard shownRequest != request else { return }
        if let image = ImageLoader.shared.cached(request) {
            show(image, for: request)
            return
        }
        showEmpty()
        do {
            let image = try await ImageLoader.shared.image(for: request)
            guard !Task.isCancelled else { return }
            show(image, for: request)
        } catch {
            guard !Task.isCancelled else { return }
            phase = .failure(error)
        }
    }

    private func show(_ image: UIImage, for request: ImageRequest) {
        phase = .success(Image(uiImage: image))
        shownRequest = request
    }

    private func showEmpty() {
        if case .empty = phase { return }
        phase = .empty
        shownRequest = nil
    }
}
