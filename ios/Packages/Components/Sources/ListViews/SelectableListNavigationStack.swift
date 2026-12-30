// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public protocol SelectableListNavigationAdoptable {
    var title: String { get }
}

public struct SelectableListNavigationStack<ViewModel: SelectableListAdoptable & SelectableListNavigationAdoptable, Content: View>: View {
    public typealias ListContent = (ViewModel.Item) -> Content
    public typealias FinishSelection = ([ViewModel.Item]) -> Void

    @State private var model: ViewModel

    private let onFinishSelection: FinishSelection
    private let listContent: ListContent

    public init(
        model: ViewModel,
        onFinishSelection: @escaping FinishSelection,
        listContent: @escaping ListContent,
    ) {
        _model = State(initialValue: model)
        self.onFinishSelection = onFinishSelection
        self.listContent = listContent
    }

    public var body: some View {
        NavigationStack {
            SelectableListView(
                model: $model,
                onFinishSelection: onFinishSelection,
                listContent: listContent,
            )
            .padding(.bottom, .scene.bottom)
            .contentMargins([.top], .medium, for: .scrollContent)
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbarDismissItem()
        }
        .sheetPresentation(.forCurrentDeviceSize(expandable: true))
    }
}
